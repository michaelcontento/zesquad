//! Traces to an OpenTelemetry collector (Honeycomb, Grafana, a local Jaeger), configured with the
//! standard `OTEL_*` environment variables and off unless `OTEL_EXPORTER_OTLP_ENDPOINT` (or
//! `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`) is set. For Honeycomb:
//!
//! ```sh
//! OTEL_EXPORTER_OTLP_ENDPOINT=https://api.honeycomb.io   # api.eu1.honeycomb.io for EU teams
//! OTEL_EXPORTER_OTLP_HEADERS=x-honeycomb-team=<ingest key>
//! ```
//!
//! Spans are what's exported: each request (named by route, never the URI) with the events
//! logged inside it, such as slow statements, and the auction ranking. Events logged outside
//! any span only go to the log.

use opentelemetry::KeyValue;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing::Subscriber;
use tracing_subscriber::Layer;
use tracing_subscriber::registry::LookupSpan;

/// Exports spans while it lives; [`Exporter::shutdown`] sends what's still queued.
pub struct Exporter {
    provider: SdkTracerProvider,
}

impl Exporter {
    /// The exporter configured by the environment, if any.
    ///
    /// # Errors
    ///
    /// When the `OTEL_*` variables don't make a working exporter.
    pub fn from_env() -> anyhow::Result<Option<Self>> {
        let configured = [
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
        ]
        .iter()
        .any(|v| std::env::var_os(v).is_some_and(|s| !s.is_empty()));
        if !configured {
            return Ok(None);
        }
        let exporter = opentelemetry_otlp::SpanExporter::builder()
            .with_http()
            .build()?;
        let resource = Resource::builder()
            .with_service_name("zesquad")
            .with_attribute(KeyValue::new("service.version", crate::version::short()))
            .build();
        let provider = SdkTracerProvider::builder()
            .with_batch_exporter(exporter)
            .with_resource(resource)
            .build();
        Ok(Some(Self { provider }))
    }

    /// The `tracing` layer that hands spans to this exporter.
    #[must_use]
    pub fn layer<S>(&self) -> impl Layer<S> + use<S>
    where
        S: Subscriber + for<'span> LookupSpan<'span>,
    {
        tracing_opentelemetry::layer().with_tracer(self.provider.tracer("zesquad"))
    }

    /// Sends the spans still queued and stops.
    pub fn shutdown(self) {
        if let Err(e) = self.provider.shutdown() {
            eprintln!("zesquad: exporting the last traces: {e}");
        }
    }
}
