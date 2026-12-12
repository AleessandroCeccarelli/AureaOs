// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit ingestion coordinator
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, synchronous ingestion boundary for the Linux Audit source.
//!
//! One call consumes at most one already size-bounded Netlink datagram. The
//! coordinator does not spawn threads, retain an unbounded queue, normalize
//! records or authorize responses.

use std::{sync::Arc, time::Instant};

use super::{
    AuditEvent, AuditEventCorrelator, AuditEventCorrelatorError, LinuxAuditSource,
    LinuxAuditSourceError,
};

use crate::{ShieldDependency, ShieldDependencyHealth, ShieldDependencyHealthMonitor};

/// Outcome of consuming at most one Netlink datagram.
#[derive(Debug)]
pub struct AuditIngestionBatch {
    events: Vec<AuditEvent>,
    messages_received: usize,
    rejected_records: usize,
    observed_loss_count: u64,
}

impl AuditIngestionBatch {
    pub fn events(&self) -> &[AuditEvent] {
        &self.events
    }

    pub fn messages_received(&self) -> usize {
        self.messages_received
    }

    /// Number of individual records rejected while processing this datagram.
    /// Other records in the same datagram are still processed.
    pub fn rejected_records(&self) -> usize {
        self.rejected_records
    }

    pub fn observed_loss_count(&self) -> u64 {
        self.observed_loss_count
    }
}

/// Synchronous coordinator joining the read-only source and bounded correlator.
pub struct LinuxAuditIngestor {
    source: LinuxAuditSource,
    correlator: AuditEventCorrelator,
    health: Option<Arc<ShieldDependencyHealthMonitor>>,
}

impl LinuxAuditIngestor {
    pub fn new(source: LinuxAuditSource, correlator: AuditEventCorrelator) -> Self {
        Self {\n            source,\n            correlator,\n            health: None,\n        }
    }

    /// Creates an ingestor that reports transport and kernel-loss transitions
    /// to the shared Shield dependency-health monitor.
    pub fn new_with_health_monitor(
        source: LinuxAuditSource,
        correlator: AuditEventCorrelator,
        health: Arc<ShieldDependencyHealthMonitor>,
    ) -> Self {
        Self {\n            source,\n            correlator,\n            health: Some(health),\n        }
    }

    fn observe_health(&self, state: ShieldDependencyHealth) {
        if let Some(health) = &self.health {
            let _ = health.observe(ShieldDependency::AuditPipeline, state);
        }
    }

    /// Consume at most one datagram and expire inactive events.
    ///
    /// The kernel datagram and individual record limits bound work and memory
    /// per call. A malformed record is counted and skipped without discarding
    /// valid sibling records from the same datagram. Transport-level failures
    /// are returned to the caller and must be reflected in service health.
    pub fn poll_once(
        &mut self,
        now: Instant,
    ) -> Result<AuditIngestionBatch, LinuxAuditIngestorError> {
        let previous_loss_count = self.source.observed_loss_count();
        let messages = match self.source.receive() {
            Ok(messages) => messages,
            Err(error) => {
                self.observe_health(ShieldDependencyHealth::Unavailable);
                return Err(LinuxAuditIngestorError::Source(error));
            }
        };
        let current_loss_count = self.source.observed_loss_count();
        self.observe_health(if current_loss_count > previous_loss_count {
            ShieldDependencyHealth::EventLoss
        } else {
            ShieldDependencyHealth::Healthy
        });
        let mut events = self.correlator.expire(now);
        let mut messages_received = 0usize;
        let mut rejected_records = 0usize;

        if let Some(messages) = messages {
            messages_received = messages.len();
            for message in messages {
                match self.correlator.push(message, now) {
                    Ok(mut emitted) => events.append(&mut emitted),
                    Err(AuditEventCorrelatorError::InvalidRecord(_)) => {
                        rejected_records = rejected_records.saturating_add(1);
                    }
                    Err(error) => return Err(LinuxAuditIngestorError::Correlator(error)),
                }
            }
        }

        Ok(AuditIngestionBatch {
            events,
            messages_received,
            rejected_records,
            observed_loss_count: self.source.observed_loss_count(),
        })
    }

    pub fn observed_loss_count(&self) -> u64 {
        self.source.observed_loss_count()
    }
}

/// Failure of the transport or correlator configuration.
#[derive(Debug)]
pub enum LinuxAuditIngestorError {
    Source(LinuxAuditSourceError),
    Correlator(AuditEventCorrelatorError),
}

impl std::fmt::Display for LinuxAuditIngestorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Source(error) => write!(f, "Linux Audit source failed: {error}"),
            Self::Correlator(error) => write!(f, "Linux Audit correlation failed: {error}"),
        }
    }
}

impl std::error::Error for LinuxAuditIngestorError {}
