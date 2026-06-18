#[cfg(feature = "std")]
use std::collections::HashMap;
#[cfg(feature = "std")]
use core::time::Duration;
#[cfg(feature = "std")]
use thiserror::Error;

/// Configuration for the CI agent tracer.
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub struct Config {
    pub service_name: String,
    pub exporter: ExporterConfig,
    pub sampler: SamplerConfig,
    pub batch: BatchConfig,
    pub shutdown_timeout: Duration,
}

/// Exporter configuration variants.
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub enum ExporterConfig {
    OtlpHttp {
        endpoint: String,
        headers: HashMap<String, String>,
    },
    OtlpGrpc {
        endpoint: String,
        headers: HashMap<String, String>,
    },
    Stdout,
    None,
}

/// Sampler configuration.
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub struct SamplerConfig {
    pub ratio: f64,
    pub parent_based: bool,
}

/// Batch span processor configuration.
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub struct BatchConfig {
    pub max_batch_size: usize,
    pub schedule_delay: Duration,
    pub max_queue_size: usize,
}

/// Configuration errors.
#[cfg(feature = "std")]
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Missing required environment variable: {0}")]
    MissingEnvVar(String),
    #[error("Invalid value for {var}: {value} - {reason}")]
    InvalidValue {
        var: String,
        value: String,
        reason: String,
    },
    #[error("Missing service name (OTEL_SERVICE_NAME)")]
    MissingServiceName,
    #[error("Invalid sampler ratio: must be between 0.0 and 1.0")]
    InvalidSamplerRatio,
    #[error("Invalid batch size: must be greater than 0")]
    InvalidBatchSize,
    #[error("Invalid shutdown timeout: must be greater than 0")]
    InvalidShutdownTimeout,
    #[error("Invalid protocol: {0} (expected 'http/protobuf' or 'grpc')")]
    InvalidProtocol(String),
}

#[cfg(feature = "std")]
impl Config {
    /// Creates a new Config from environment variables.
    ///
    /// Supported environment variables:
    /// - `OTEL_SERVICE_NAME` (required): Service name for traces
    /// - `OTEL_EXPORTER_OTLP_ENDPOINT`: OTLP endpoint URL
    /// - `OTEL_EXPORTER_OTLP_PROTOCOL`: "http/protobuf" or "grpc"
    /// - `OTEL_TRACES_SAMPLER`: "traceidratio" or "parentbased_traceidratio"
    /// - `OTEL_TRACES_SAMPLER_ARG`: Ratio value (e.g., "0.1")
    /// - `CIA_BATCH_MAX_SIZE`: Max batch size (default: 512)
    /// - `CIA_BATCH_DELAY_MS`: Schedule delay in milliseconds (default: 5000)
    /// - `CIA_SHUTDOWN_TIMEOUT_MS`: Shutdown timeout in milliseconds (default: 30000)
    pub fn from_env() -> Result<Self, ConfigError> {
        let service_name = std::env::var("OTEL_SERVICE_NAME")
            .map_err(|_| ConfigError::MissingEnvVar("OTEL_SERVICE_NAME".to_string()))?;

        // Exporter configuration
        let exporter = if let Ok(endpoint) = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT") {
            let protocol = std::env::var("OTEL_EXPORTER_OTLP_PROTOCOL")
                .unwrap_or_else(|_| "http/protobuf".to_string());

            let mut headers = HashMap::new();
            // Parse headers from OTEL_EXPORTER_OTLP_HEADERS if present
            if let Ok(headers_str) = std::env::var("OTEL_EXPORTER_OTLP_HEADERS") {
                for pair in headers_str.split(',') {
                    if let Some((k, v)) = pair.split_once('=') {
                        headers.insert(k.trim().to_string(), v.trim().to_string());
                    }
                }
            }

            match protocol.as_str() {
                "http/protobuf" => ExporterConfig::OtlpHttp { endpoint, headers },
                "grpc" => ExporterConfig::OtlpGrpc { endpoint, headers },
                _ => return Err(ConfigError::InvalidProtocol(protocol)),
            }
        } else {
            // Default to stdout if no endpoint configured
            ExporterConfig::Stdout
        };

        // Sampler configuration
        let sampler = SamplerConfig {
            ratio: std::env::var("OTEL_TRACES_SAMPLER_ARG")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1.0),
            parent_based: std::env::var("OTEL_TRACES_SAMPLER")
                .map(|v| v == "parentbased_traceidratio")
                .unwrap_or(false),
        };

        // Batch configuration
        let batch = BatchConfig {
            max_batch_size: std::env::var("CIA_BATCH_MAX_SIZE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(512),
            schedule_delay: Duration::from_millis(
                std::env::var("CIA_BATCH_DELAY_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(5000),
            ),
            max_queue_size: std::env::var("CIA_BATCH_MAX_QUEUE_SIZE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(2048),
        };

        // Shutdown timeout
        let shutdown_timeout = Duration::from_millis(
            std::env::var("CIA_SHUTDOWN_TIMEOUT_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30000),
        );

        let config = Self {
            service_name,
            exporter,
            sampler,
            batch,
            shutdown_timeout,
        };

        config.validate()?;
        Ok(config)
    }

    /// Validates the configuration.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.service_name.is_empty() {
            return Err(ConfigError::MissingServiceName);
        }
        if !(0.0..=1.0).contains(&self.sampler.ratio) {
            return Err(ConfigError::InvalidSamplerRatio);
        }
        if self.batch.max_batch_size == 0 {
            return Err(ConfigError::InvalidBatchSize);
        }
        if self.shutdown_timeout.as_millis() == 0 {
            return Err(ConfigError::InvalidShutdownTimeout);
        }
        Ok(())
    }
}

#[cfg(feature = "std")]
impl Default for BatchConfig {
    fn default() -> Self {
        Self {
            max_batch_size: 512,
            schedule_delay: Duration::from_secs(5),
            max_queue_size: 2048,
        }
    }
}

#[cfg(feature = "std")]
impl Default for SamplerConfig {
    fn default() -> Self {
        Self {
            ratio: 1.0,
            parent_based: false,
        }
    }
}

#[cfg(all(feature = "std", test))]
mod tests {
    use super::*;
    use std::env;

    fn clear_env() {
        unsafe {
            env::remove_var("OTEL_SERVICE_NAME");
            env::remove_var("OTEL_EXPORTER_OTLP_ENDPOINT");
            env::remove_var("OTEL_EXPORTER_OTLP_PROTOCOL");
            env::remove_var("OTEL_TRACES_SAMPLER");
            env::remove_var("OTEL_TRACES_SAMPLER_ARG");
            env::remove_var("CIA_BATCH_MAX_SIZE");
            env::remove_var("CIA_BATCH_DELAY_MS");
            env::remove_var("CIA_BATCH_MAX_QUEUE_SIZE");
            env::remove_var("CIA_SHUTDOWN_TIMEOUT_MS");
            env::remove_var("OTEL_EXPORTER_OTLP_HEADERS");
        }
    }

    #[test]
    fn test_from_env_with_defaults() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }

        let config = Config::from_env().expect("Should parse with defaults");
        assert_eq!(config.service_name, "test-service");
        assert!(matches!(config.exporter, ExporterConfig::Stdout));
        assert_eq!(config.sampler.ratio, 1.0);
        assert!(!config.sampler.parent_based);
        assert_eq!(config.batch.max_batch_size, 512);
        assert_eq!(config.batch.schedule_delay, Duration::from_secs(5));
        assert_eq!(config.batch.max_queue_size, 2048);
        assert_eq!(config.shutdown_timeout, Duration::from_secs(30));
    }

    #[test]
    fn test_from_env_with_otlp_http() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }
        unsafe { env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318/v1/traces"); }
        unsafe { env::set_var("OTEL_EXPORTER_OTLP_PROTOCOL", "http/protobuf"); }

        let config = Config::from_env().expect("Should parse OTLP HTTP config");
        match config.exporter {
            ExporterConfig::OtlpHttp { endpoint, headers } => {
                assert_eq!(endpoint, "http://localhost:4318/v1/traces");
                assert!(headers.is_empty());
            }
            _ => panic!("Expected OtlpHttp variant"),
        }
    }

    #[test]
    fn test_from_env_with_otlp_grpc() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }
        unsafe { env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4317"); }
        unsafe { env::set_var("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"); }

        let config = Config::from_env().expect("Should parse OTLP gRPC config");
        match config.exporter {
            ExporterConfig::OtlpGrpc { endpoint, headers } => {
                assert_eq!(endpoint, "http://localhost:4317");
                assert!(headers.is_empty());
            }
            _ => panic!("Expected OtlpGrpc variant"),
        }
    }

    #[test]
    fn test_from_env_with_sampler_config() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }
        unsafe { env::set_var("OTEL_TRACES_SAMPLER", "parentbased_traceidratio"); }
        unsafe { env::set_var("OTEL_TRACES_SAMPLER_ARG", "0.5"); }

        let config = Config::from_env().expect("Should parse sampler config");
        assert_eq!(config.sampler.ratio, 0.5);
        assert!(config.sampler.parent_based);
    }

    #[test]
    fn test_from_env_with_batch_config() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }
        unsafe { env::set_var("CIA_BATCH_MAX_SIZE", "1024"); }
        unsafe { env::set_var("CIA_BATCH_DELAY_MS", "10000"); }
        unsafe { env::set_var("CIA_BATCH_MAX_QUEUE_SIZE", "4096"); }
        unsafe { env::set_var("CIA_SHUTDOWN_TIMEOUT_MS", "60000"); }

        let config = Config::from_env().expect("Should parse batch config");
        assert_eq!(config.batch.max_batch_size, 1024);
        assert_eq!(config.batch.schedule_delay, Duration::from_secs(10));
        assert_eq!(config.batch.max_queue_size, 4096);
        assert_eq!(config.shutdown_timeout, Duration::from_secs(60));
    }

    #[test]
    fn test_from_env_with_headers() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }
        unsafe { env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318/v1/traces"); }
        unsafe { env::set_var("OTEL_EXPORTER_OTLP_HEADERS", "Authorization=Bearer token,Custom-Header=value"); }

        let config = Config::from_env().expect("Should parse headers");
        match config.exporter {
            ExporterConfig::OtlpHttp { headers, .. } => {
                assert_eq!(headers.get("Authorization"), Some(&"Bearer token".to_string()));
                assert_eq!(headers.get("Custom-Header"), Some(&"value".to_string()));
            }
            _ => panic!("Expected OtlpHttp variant"),
        }
    }

    #[test]
    fn test_validate_rejects_empty_service_name() {
        let config = Config {
            service_name: String::new(),
            exporter: ExporterConfig::Stdout,
            sampler: SamplerConfig::default(),
            batch: BatchConfig::default(),
            shutdown_timeout: Duration::from_secs(30),
        };
        assert!(matches!(config.validate(), Err(ConfigError::MissingServiceName)));
    }

    #[test]
    fn test_validate_rejects_invalid_sampler_ratio() {
        let config = Config {
            service_name: "test".to_string(),
            exporter: ExporterConfig::Stdout,
            sampler: SamplerConfig { ratio: 1.5, parent_based: false },
            batch: BatchConfig::default(),
            shutdown_timeout: Duration::from_secs(30),
        };
        assert!(matches!(config.validate(), Err(ConfigError::InvalidSamplerRatio)));
    }

    #[test]
    fn test_validate_rejects_zero_batch_size() {
        let config = Config {
            service_name: "test".to_string(),
            exporter: ExporterConfig::Stdout,
            sampler: SamplerConfig::default(),
            batch: BatchConfig {
                max_batch_size: 0,
                ..BatchConfig::default()
            },
            shutdown_timeout: Duration::from_secs(30),
        };
        assert!(matches!(config.validate(), Err(ConfigError::InvalidBatchSize)));
    }

    #[test]
    fn test_validate_rejects_zero_shutdown_timeout() {
        let config = Config {
            service_name: "test".to_string(),
            exporter: ExporterConfig::Stdout,
            sampler: SamplerConfig::default(),
            batch: BatchConfig::default(),
            shutdown_timeout: Duration::from_millis(0),
        };
        assert!(matches!(config.validate(), Err(ConfigError::InvalidShutdownTimeout)));
    }

    #[test]
    fn test_validate_rejects_invalid_protocol() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }
        unsafe { env::set_var("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318"); }
        unsafe { env::set_var("OTEL_EXPORTER_OTLP_PROTOCOL", "invalid"); }

        let result = Config::from_env();
        assert!(matches!(result, Err(ConfigError::InvalidProtocol(_))));
    }
}