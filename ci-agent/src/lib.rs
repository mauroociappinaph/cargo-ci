//! ci-agent: OpenTelemetry AI observability for CI/CD pipelines
//!
//! This crate provides distributed tracing with GenAI semantic conventions
//! for correlating CI/CD task execution with LLM calls.

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(feature = "std")]
mod config;
#[cfg(feature = "std")]
mod tracer;
#[cfg(feature = "std")]
mod exporters;
// #[cfg(all(feature = "std", feature = "testing"))]
// mod testing;  // Phase 3: testing module
//
// #[cfg(all(feature = "std", any(feature = "otlp-http", feature = "otlp-grpc", feature = "stdout")))]
// mod spans;    // Phase 2: span builders
//
// #[cfg(all(feature = "std", any(feature = "otlp-http", feature = "otlp-grpc", feature = "stdout")))]
// mod semconv;  // Phase 2: semantic conventions
//
// #[cfg(all(feature = "std", any(feature = "otlp-http", feature = "otlp-grpc", feature = "stdout")))]
// mod evidence; // Phase 4: evidence events

#[cfg(feature = "std")]
pub use config::{Config, ConfigError, ExporterConfig, SamplerConfig, BatchConfig};
#[cfg(feature = "std")]
pub use tracer::{CiaAgent, InitError};

// #[cfg(all(feature = "std", feature = "testing"))]
// pub use testing::{InMemorySpanExporter, DeterministicSampler};  // Phase 3

/// Zero-cost stub when no features are enabled.
#[cfg(not(feature = "std"))]
pub struct CiaAgent;

#[cfg(not(feature = "std"))]
impl CiaAgent {
    pub fn init() -> Result<Self, crate::NoStdError> {
        Ok(CiaAgent)
    }

    pub fn tracer() -> Option<()> {
        None
    }

    pub fn is_healthy(&self) -> bool {
        false
    }
}

/// Error type for no-std mode
#[cfg(not(feature = "std"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoStdError {
    FeatureRequired,
}