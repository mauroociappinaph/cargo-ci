#[cfg(feature = "std")]
use crate::config::ExporterConfig;
#[cfg(feature = "std")]
use opentelemetry_otlp::WithExportConfig;
#[cfg(feature = "std")]
use opentelemetry_otlp::WithHttpConfig;
#[cfg(feature = "std")]
use opentelemetry_sdk::export::trace::{ExportResult, SpanData, SpanExporter};
#[cfg(feature = "std")]
use opentelemetry_sdk::Resource;
#[cfg(feature = "std")]
use std::future::Future;
#[cfg(feature = "std")]
use std::pin::Pin;
#[cfg(feature = "std")]
use thiserror::Error;

/// Wrapper type to allow implementing SpanExporter for boxed trait objects
#[cfg(feature = "std")]
#[derive(Debug)]
pub struct BoxedSpanExporter(pub Box<dyn SpanExporter>);

#[cfg(feature = "std")]
impl SpanExporter for BoxedSpanExporter {
    fn export(&mut self, batch: Vec<SpanData>) -> Pin<Box<dyn Future<Output = ExportResult> + Send + 'static>> {
        self.0.export(batch)
    }

    fn shutdown(&mut self) {
        self.0.shutdown()
    }

    fn force_flush(&mut self) -> Pin<Box<dyn Future<Output = ExportResult> + Send + 'static>> {
        self.0.force_flush()
    }

    fn set_resource(&mut self, resource: &Resource) {
        self.0.set_resource(resource)
    }
}

/// Error type for exporter operations.
#[cfg(feature = "std")]
#[derive(Debug, Error)]
pub enum ExporterError {
    #[error("Failed to build OTLP HTTP exporter: {0}")]
    OtlpHttp(String),
    #[error("Failed to build OTLP gRPC exporter: {0}")]
    OtlpGrpc(String),
    #[error("Failed to build stdout exporter: {0}")]
    Stdout(String),
    #[error("Invalid exporter config for builder: {0}")]
    InvalidConfig(String),
}

/// Trait for building span exporters from configuration.
#[cfg(feature = "std")]
pub trait SpanExporterBuilder: Send + Sync {
    fn build(&self, config: &ExporterConfig) -> Result<BoxedSpanExporter, ExporterError>;
}

/// OTLP HTTP exporter builder.
#[cfg(all(feature = "std", feature = "otlp-http"))]
pub struct OtlpHttpExporterBuilder;

#[cfg(all(feature = "std", feature = "otlp-http"))]
impl SpanExporterBuilder for OtlpHttpExporterBuilder {
    fn build(&self, config: &ExporterConfig) -> Result<BoxedSpanExporter, ExporterError> {
        let ExporterConfig::OtlpHttp { endpoint, headers } = config else {
            return Err(ExporterError::InvalidConfig("Expected OtlpHttp config".to_string()));
        };

        let mut builder = opentelemetry_otlp::SpanExporter::builder()
            .with_http()
            .with_endpoint(endpoint);

        if !headers.is_empty() {
            builder = builder.with_headers(headers.clone());
        }

        let exporter = builder
            .build()
            .map_err(|e| ExporterError::OtlpHttp(e.to_string()))?;

        Ok(BoxedSpanExporter(Box::new(exporter)))
    }
}

/// OTLP gRPC exporter builder.
#[cfg(all(feature = "std", feature = "otlp-grpc"))]
pub struct OtlpGrpcExporterBuilder;

#[cfg(all(feature = "std", feature = "otlp-grpc"))]
impl SpanExporterBuilder for OtlpGrpcExporterBuilder {
    fn build(&self, config: &ExporterConfig) -> Result<BoxedSpanExporter, ExporterError> {
        let ExporterConfig::OtlpGrpc { endpoint, headers } = config else {
            return Err(ExporterError::InvalidConfig("Expected OtlpGrpc config".to_string()));
        };

        let mut builder = opentelemetry_otlp::SpanExporter::builder()
            .with_tonic()
            .with_endpoint(endpoint);

        if !headers.is_empty() {
            builder = builder.with_metadata(headers.clone());
        }

        let exporter = builder
            .build()
            .map_err(|e| ExporterError::OtlpGrpc(e.to_string()))?;

        Ok(BoxedSpanExporter(Box::new(exporter)))
    }
}

/// Stdout exporter builder.
#[cfg(all(feature = "std", feature = "stdout"))]
pub struct StdoutExporterBuilder;

#[cfg(all(feature = "std", feature = "stdout"))]
impl SpanExporterBuilder for StdoutExporterBuilder {
    fn build(&self, _config: &ExporterConfig) -> Result<BoxedSpanExporter, ExporterError> {
        let exporter = opentelemetry_stdout::SpanExporter::default();
        Ok(BoxedSpanExporter(Box::new(exporter)))
    }
}

/// No-op exporter builder (always available).
#[cfg(feature = "std")]
pub struct NoopExporterBuilder;

#[cfg(feature = "std")]
impl SpanExporterBuilder for NoopExporterBuilder {
    fn build(&self, _config: &ExporterConfig) -> Result<BoxedSpanExporter, ExporterError> {
        Ok(BoxedSpanExporter(Box::new(NoopSpanExporter)))
    }
}

/// No-op span exporter that discards all spans.
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
struct NoopSpanExporter;

#[cfg(feature = "std")]
impl SpanExporter for NoopSpanExporter {
    fn export(&mut self, _batch: Vec<SpanData>) -> Pin<Box<dyn Future<Output = ExportResult> + Send + 'static>> {
        Box::pin(async { Ok(()) })
    }

    fn shutdown(&mut self) {}
}

/// Selects the appropriate exporter builder based on configuration.
#[cfg(feature = "std")]
pub fn select_exporter_builder(config: &ExporterConfig) -> std::sync::Arc<dyn SpanExporterBuilder> {
    match config {
        #[cfg(feature = "otlp-http")]
        ExporterConfig::OtlpHttp { .. } => std::sync::Arc::new(OtlpHttpExporterBuilder),
        #[cfg(feature = "otlp-grpc")]
        ExporterConfig::OtlpGrpc { .. } => std::sync::Arc::new(OtlpGrpcExporterBuilder),
        #[cfg(feature = "stdout")]
        ExporterConfig::Stdout => std::sync::Arc::new(StdoutExporterBuilder),
        ExporterConfig::None => std::sync::Arc::new(NoopExporterBuilder),
        // Fallback when feature not enabled
        #[cfg(not(feature = "otlp-http"))]
        ExporterConfig::OtlpHttp { .. } => std::sync::Arc::new(NoopExporterBuilder),
        #[cfg(not(feature = "otlp-grpc"))]
        ExporterConfig::OtlpGrpc { .. } => std::sync::Arc::new(NoopExporterBuilder),
        #[cfg(not(feature = "stdout"))]
        ExporterConfig::Stdout => std::sync::Arc::new(NoopExporterBuilder),
    }
}

#[cfg(all(feature = "std", test))]
mod tests {
    use super::*;
    use crate::config::ExporterConfig;
    use std::collections::HashMap;

    #[test]
    fn test_select_exporter_builder_otlp_http() {
        let config = ExporterConfig::OtlpHttp {
            endpoint: "http://localhost:4318".to_string(),
            headers: HashMap::new(),
        };
        let builder = select_exporter_builder(&config);
        // Verify builder can build (feature-dependent)
        // Note: OTLP HTTP builder may fail to connect to dummy endpoint in tests
        #[cfg(feature = "otlp-http")]
        {
            let result = builder.build(&config);
            // May fail with connection error, but should not be InvalidConfig
            assert!(!matches!(result, Err(ExporterError::InvalidConfig(_))), "Should not be InvalidConfig");
        }
        #[cfg(not(feature = "otlp-http"))]
        {
            let result = builder.build(&config);
            assert!(result.is_ok(), "Should build noop exporter when feature disabled");
        }
    }

    #[test]
    fn test_select_exporter_builder_otlp_grpc() {
        let config = ExporterConfig::OtlpGrpc {
            endpoint: "http://localhost:4317".to_string(),
            headers: HashMap::new(),
        };
        let builder = select_exporter_builder(&config);
        let result = builder.build(&config);
        #[cfg(feature = "otlp-grpc")]
        assert!(result.is_ok(), "Should build OTLP gRPC exporter when feature enabled");
        #[cfg(not(feature = "otlp-grpc"))]
        assert!(result.is_ok(), "Should build noop exporter when feature disabled");
    }

    #[test]
    fn test_select_exporter_builder_stdout() {
        let config = ExporterConfig::Stdout;
        let builder = select_exporter_builder(&config);
        let result = builder.build(&config);
        #[cfg(feature = "stdout")]
        assert!(result.is_ok(), "Should build stdout exporter when feature enabled");
        #[cfg(not(feature = "stdout"))]
        assert!(result.is_ok(), "Should build noop exporter when feature disabled");
    }

    #[test]
    fn test_select_exporter_builder_none() {
        let config = ExporterConfig::None;
        let builder = select_exporter_builder(&config);
        let result = builder.build(&config);
        assert!(result.is_ok(), "Should build noop exporter for None config");
    }

    #[test]
    fn test_noop_exporter_builder() {
        let builder = NoopExporterBuilder;
        let config = ExporterConfig::None;
        let exporter = builder.build(&config).expect("Should build noop exporter");
        // Just verify it implements the trait
        let _ = exporter;
    }

    #[cfg(feature = "otlp-http")]
    #[test]
    fn test_otlp_http_exporter_builder_invalid_config() {
        let builder = OtlpHttpExporterBuilder;
        let config = ExporterConfig::Stdout;
        let result = builder.build(&config);
        assert!(matches!(result, Err(ExporterError::InvalidConfig(_))));
    }

    #[cfg(feature = "otlp-grpc")]
    #[test]
    fn test_otlp_grpc_exporter_builder_invalid_config() {
        let builder = OtlpGrpcExporterBuilder;
        let config = ExporterConfig::Stdout;
        let result = builder.build(&config);
        assert!(matches!(result, Err(ExporterError::InvalidConfig(_))));
    }
}