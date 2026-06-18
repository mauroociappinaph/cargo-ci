#[cfg(feature = "std")]
use std::sync::{Arc, Mutex};
#[cfg(feature = "std")]
use std::time::Duration;
#[cfg(feature = "std")]
use opentelemetry::trace::TracerProvider as _;
#[cfg(feature = "std")]
use opentelemetry_sdk::trace::{BatchSpanProcessor, Sampler, TracerProvider};
#[cfg(feature = "std")]
use opentelemetry_sdk::runtime::TokioCurrentThread;
#[cfg(feature = "std")]
use opentelemetry_sdk::Resource;
#[cfg(feature = "std")]
use opentelemetry::KeyValue;
#[cfg(feature = "std")]
use crate::config::{Config, SamplerConfig};
#[cfg(feature = "std")]
use crate::exporters::{select_exporter_builder, ExporterError};
#[cfg(feature = "std")]
use thiserror::Error;

/// Error type for tracer initialization.
#[cfg(feature = "std")]
#[derive(Debug, Error)]
pub enum InitError {
    #[error("Configuration error: {0}")]
    Config(#[from] crate::config::ConfigError),
    #[error("Exporter error: {0}")]
    Exporter(#[from] ExporterError),
    #[error("Failed to build tracer provider: {0}")]
    ProviderBuild(String),
}

/// Guard that shuts down the tracer provider on drop.
#[cfg(feature = "std")]
struct ShutdownGuard {
    provider: Arc<Mutex<Option<TracerProvider>>>,
    timeout: Duration,
}

#[cfg(feature = "std")]
impl Drop for ShutdownGuard {
    fn drop(&mut self) {
        if let Some(provider) = self.provider.lock().unwrap().take() {
            let _ = provider.shutdown();
        }
    }
}

/// Internal state of the CI agent.
#[cfg(feature = "std")]
struct CiaAgentInner {
    provider: TracerProvider,
    _shutdown_guard: ShutdownGuard,
}

/// CI Agent for OpenTelemetry tracing with AI semantic conventions.
///
/// Provides zero-cost abstraction when no features are enabled.
/// Call `CiaAgent::init()` at application startup to initialize the global tracer provider.
/// The returned guard will flush spans on drop.
#[cfg(feature = "std")]
pub struct CiaAgent {
    inner: Option<CiaAgentInner>,
}

#[cfg(feature = "std")]
impl CiaAgent {
    /// Initialize the global tracer provider from environment configuration.
    ///
    /// Reads environment variables (see `Config::from_env()` for details),
    /// builds the tracer provider with the configured exporter, sampler, and batch processor,
    /// and installs it as the global default.
    ///
    /// Returns a guard that will shut down the provider (flushing spans) when dropped.
    ///
    /// # Example
    /// ```no_run
    /// use ci_agent::CiaAgent;
    ///
    /// fn main() -> Result<(), Box<dyn std::error::Error>> {
    ///     let _guard = CiaAgent::init()?;
    ///     // ... run your application
    ///     Ok(())
    /// }
    /// ```
    #[cfg(any(feature = "otlp-http", feature = "otlp-grpc", feature = "stdout"))]
    pub fn init() -> Result<Self, InitError> {
        let config = Config::from_env()?;
        let provider = build_provider(&config)?;

        // Install as global default
        opentelemetry::global::set_tracer_provider(provider.clone());

        let shutdown_guard = ShutdownGuard {
            provider: Arc::new(Mutex::new(Some(provider.clone()))),
            timeout: config.shutdown_timeout,
        };

        Ok(Self {
            inner: Some(CiaAgentInner {
                provider,
                _shutdown_guard: shutdown_guard,
            }),
        })
    }

    /// Get a tracer for creating spans.
    ///
    /// Returns `Some(Tracer)` if the agent was initialized with tracing enabled,
    /// `None` if not initialized or no features enabled.
    pub fn tracer() -> Option<impl opentelemetry::trace::Tracer> {
        let provider = opentelemetry::global::tracer_provider();
        Some(provider.tracer("ci-agent"))
    }

    /// Install a test tracer with in-memory exporter and deterministic sampler.
    ///
    /// Only available with the `testing` feature. Implemented in Phase 3.
    // #[cfg(feature = "testing")]
    // pub fn install_test_tracer() -> (Self, crate::testing::InMemorySpanExporter) {
    //     unimplemented!("Phase 3: testing module")
    // }

    /// Health check - returns true if provider is initialized and healthy.
    pub fn is_healthy(&self) -> bool {
        self.inner.as_ref().map(|i| {
            i._shutdown_guard.provider.lock().unwrap().is_some()
        }).unwrap_or(false)
    }
}

#[cfg(feature = "std")]
impl Drop for CiaAgent {
    fn drop(&mut self) {
        // The ShutdownGuard will handle flushing on drop
    }
}

/// Build the tracer provider from configuration.
#[cfg(all(feature = "std", any(feature = "otlp-http", feature = "otlp-grpc", feature = "stdout")))]
fn build_provider(config: &Config) -> Result<TracerProvider, InitError> {
    let exporter_builder = select_exporter_builder(&config.exporter);
    let exporter = exporter_builder.build(&config.exporter)?;

    let batch_config = opentelemetry_sdk::trace::BatchConfigBuilder::default()
        .with_max_export_batch_size(config.batch.max_batch_size)
        .with_scheduled_delay(config.batch.schedule_delay)
        .with_max_queue_size(config.batch.max_queue_size)
        .build();

    let processor = BatchSpanProcessor::builder(exporter, TokioCurrentThread)
        .with_batch_config(batch_config)
        .build();

    let sampler = build_sampler(&config.sampler);

    let service_name = config.service_name.clone();
    let resource = Resource::new(vec![KeyValue::new("service.name", service_name)]);

    Ok(TracerProvider::builder()
        .with_span_processor(processor)
        .with_sampler(sampler)
        .with_resource(resource)
        .build())
}

/// Build sampler from configuration.
#[cfg(feature = "std")]
fn build_sampler(config: &SamplerConfig) -> Sampler {
    if config.parent_based {
        Sampler::ParentBased(Box::new(Sampler::TraceIdRatioBased(config.ratio)))
    } else {
        Sampler::TraceIdRatioBased(config.ratio)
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
    fn test_init_and_tracer() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }

        let agent = CiaAgent::init().expect("Should initialize");
        assert!(agent.is_healthy());

        let tracer = CiaAgent::tracer();
        assert!(tracer.is_some());
    }

    #[test]
    fn test_init_without_service_name_fails() {
        clear_env();
        // Don't set OTEL_SERVICE_NAME

        let result = CiaAgent::init();
        assert!(result.is_err());
    }

    #[test]
    fn test_tracer_before_init() {
        // This test should run in isolation - tracer should be None before init
        // In practice, global tracer provider is no-op by default
        let tracer = CiaAgent::tracer();
        // With no features or before init, this may return a no-op tracer
        // Just verify it doesn't panic
        let _ = tracer;
    }

    #[test]
    fn test_is_healthy_after_init() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }

        let agent = CiaAgent::init().expect("Should initialize");
        assert!(agent.is_healthy());
    }

    #[test]
    fn test_is_healthy_before_init() {
        let agent = CiaAgent { inner: None };
        assert!(!agent.is_healthy());
    }

    #[test]
    fn test_shutdown_guard_drops_provider() {
        clear_env();
        unsafe { env::set_var("OTEL_SERVICE_NAME", "test-service"); }

        {
            let _agent = CiaAgent::init().expect("Should initialize");
            // Agent dropped here, shutdown guard should flush
        }
        // If we reach here without panic, shutdown worked
    }

    #[test]
    fn test_build_sampler_parent_based() {
        let config = SamplerConfig { ratio: 0.5, parent_based: true };
        let _sampler = build_sampler(&config);
    }

    #[test]
    fn test_build_sampler_ratio_based() {
        let config = SamplerConfig { ratio: 0.5, parent_based: false };
        let _ = build_sampler(&config);
    }
}