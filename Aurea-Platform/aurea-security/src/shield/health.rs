// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield dependency health transition monitor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deduplicates typed dependency-health changes before they enter the audit journal.
//!
//! This is a state tracker, not a sensor. Trusted service adapters must supply
//! observations obtained from their own bounded health checks.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

/// A dependency whose health affects the effective Shield protection posture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldDependency {
    Scanner,
    ThreatDatabase,
    AuditPipeline,
}

impl ShieldDependency {
    const fn index(self) -> usize {
        match self {
            Self::Scanner => 0,
            Self::ThreatDatabase => 1,
            Self::AuditPipeline => 2,
        }
    }
}

/// Normalized dependency health. No arbitrary diagnostic text is retained.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShieldDependencyHealth {
    Healthy,
    Unavailable,
    Stale,
    EventLoss,
}

/// Trusted sink for dependency-health transitions.
pub trait ShieldDependencyEventRecorder: Send + Sync {
    fn record_dependency_transition(
        &self,
        dependency: ShieldDependency,
        previous: Option<ShieldDependencyHealth>,
        current: ShieldDependencyHealth,
    ) -> std::io::Result<()>;
}

/// Emits only changes in observed dependency state; repeated polls are silent.
///
/// The first Healthy observation establishes a baseline without producing an
/// event. An initially unhealthy dependency is recorded immediately.
pub struct ShieldDependencyHealthMonitor {
    states: Mutex<[Option<ShieldDependencyHealth>; 3]>,
    recorder: std::sync::Arc<dyn ShieldDependencyEventRecorder>,
    audit_recording_healthy: AtomicBool,
}

impl ShieldDependencyHealthMonitor {
    pub fn new(recorder: std::sync::Arc<dyn ShieldDependencyEventRecorder>) -> Self {
        Self {
            states: Mutex::new([None; 3]),
            recorder,
            audit_recording_healthy: AtomicBool::new(true),
        }
    }

    /// Applies one trusted observation and records it only if it changes state.
    pub fn observe(
        &self,
        dependency: ShieldDependency,
        current: ShieldDependencyHealth,
    ) -> std::io::Result<()> {
        let mut states = self
            .states
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let slot = &mut states[dependency.index()];
        let previous = *slot;
        if previous == Some(current) {
            return Ok(());
        }
        if current == ShieldDependencyHealth::Healthy && previous.is_none() {
            *slot = Some(current);
            return Ok(());
        }

        if let Err(error) = self
            .recorder
            .record_dependency_transition(dependency, previous, current)
        {
            // Keep the last successfully journaled state so the next trusted
            // observation can retry this transition instead of losing it.
            self.audit_recording_healthy.store(false, Ordering::Release);
            return Err(error);
        }
        *slot = Some(current);
        Ok(())
    }

    /// Returns false permanently after the first failed transition write.
    pub fn audit_recording_healthy(&self) -> bool {
        self.audit_recording_healthy.load(Ordering::Acquire)
    }

    pub fn state(&self, dependency: ShieldDependency) -> Option<ShieldDependencyHealth> {
        self.states
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)[dependency.index()]
    }
}
