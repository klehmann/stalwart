/*
 * SPDX-FileCopyrightText: 2020 Stalwart Labs LLC <hello@stalw.art>
 *
 * SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-SEL
 */

use crate::config::telemetry::OtelMetrics;
use std::time::SystemTime;
use trc::TelemetryEvent;

impl OtelMetrics {
    /// Mindoo build: pushing metrics over OTLP needs constructors for the
    /// metric data types that only Stalwart's non-public opentelemetry fork
    /// provides (the crates.io releases keep them crate-private). The push is
    /// skipped and reported; Stalwart's own metrics and traces are unaffected.
    pub async fn push_metrics(&self, _is_enterprise: bool, _start_time: SystemTime) {
        let _ = (&self.resource, &self.instrumentation, &self.exporter);
        trc::event!(
            Telemetry(TelemetryEvent::OtelMetricsExporterError),
            Reason = "OTLP metrics export is not available in this build",
        );
    }

    pub fn enable_errors() {
        // TODO: Remove this when the OpenTelemetry SDK supports error handling
        /*let _ = set_error_handler(|error| {
            trc::event!(
                Telemetry(TelemetryEvent::OtelMetricsExporterError),
                Reason = error.to_string(),
            );
        });*/
    }
}
