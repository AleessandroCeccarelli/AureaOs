// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Provisional, per-device capture sessions for guided touchscreen calibration.

use std::collections::HashMap;

use aurea_desktop_api::input::InputDeviceId;

use super::touchscreen_calibration::{TouchscreenCalibration, TouchscreenCalibrationError};

/// Five balanced targets: four inset corners followed by the centre.
pub const TOUCHSCREEN_CALIBRATION_TARGETS: [(f64, f64); 5] = [
    (0.08, 0.08),
    (0.92, 0.08),
    (0.92, 0.92),
    (0.08, 0.92),
    (0.5, 0.5),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchscreenCalibrationSessionError {
    AlreadyActive,
    NotActive,
    UnknownDevice,
    InvalidMeasurement,
    CaptureComplete,
    NotReady,
    PoorFit,
    Fit(TouchscreenCalibrationError),
}

#[derive(Debug, Clone)]
struct Session {
    samples: Vec<(f64, f64, f64, f64)>,
    candidate: Option<TouchscreenCalibration>,
    active_contact: Option<(u32, f64, f64)>,
}

/// Owns provisional calibration captures without changing active profiles.
#[derive(Debug, Default)]
pub struct TouchscreenCalibrationSessions {
    sessions: HashMap<InputDeviceId, Session>,
}

impl TouchscreenCalibrationSessions {
    /// Starts a fresh capture. An existing session must be explicitly cancelled.
    pub fn begin(
        &mut self,
        device: InputDeviceId,
    ) -> Result<(), TouchscreenCalibrationSessionError> {
        if self.sessions.contains_key(&device) {
            return Err(TouchscreenCalibrationSessionError::AlreadyActive);
        }
        self.sessions.insert(
            device,
            Session {
                samples: Vec::with_capacity(TOUCHSCREEN_CALIBRATION_TARGETS.len()),
                candidate: None,
                active_contact: None,
            },
        );
        Ok(())
    }

    /// Returns the next target, or None once all five targets were captured.
    pub fn next_target(
        &self,
        device: InputDeviceId,
    ) -> Result<Option<(f64, f64)>, TouchscreenCalibrationSessionError> {
        let session = self
            .sessions
            .get(&device)
            .ok_or(TouchscreenCalibrationSessionError::NotActive)?;
        Ok(TOUCHSCREEN_CALIBRATION_TARGETS
            .get(session.samples.len())
            .copied())
    }

    /// Records one normalized physical measurement for the current target.
    /// The fifth sample creates a candidate but never activates or persists it.
    pub fn record(
        &mut self,
        device: InputDeviceId,
        measured_x: f64,
        measured_y: f64,
    ) -> Result<Option<TouchscreenCalibration>, TouchscreenCalibrationSessionError> {
        if !measured_x.is_finite()
            || !measured_y.is_finite()
            || !(0.0..=1.0).contains(&measured_x)
            || !(0.0..=1.0).contains(&measured_y)
        {
            return Err(TouchscreenCalibrationSessionError::InvalidMeasurement);
        }

        let session = self
            .sessions
            .get_mut(&device)
            .ok_or(TouchscreenCalibrationSessionError::NotActive)?;
        if session.candidate.is_some() {
            return Err(TouchscreenCalibrationSessionError::CaptureComplete);
        }
        let (target_x, target_y) = *TOUCHSCREEN_CALIBRATION_TARGETS
            .get(session.samples.len())
            .ok_or(TouchscreenCalibrationSessionError::CaptureComplete)?;
        session
            .samples
            .push((measured_x, measured_y, target_x, target_y));

        if session.samples.len() != TOUCHSCREEN_CALIBRATION_TARGETS.len() {
            return Ok(None);
        }

        let candidate = match TouchscreenCalibration::fit_from_samples(&session.samples) {
            Ok(candidate) => candidate,
            Err(error) => {
                // A failed fit must not strand the session at five samples with
                // no candidate and no remaining target. Discard the invalid
                // capture so the guided flow can restart cleanly.
                session.samples.clear();
                session.candidate = None;
                session.active_contact = None;
                return Err(TouchscreenCalibrationSessionError::Fit(error));
            }
        };

        // Least-squares fitting can produce an invertible transform even when
        // one target was touched far from its marker. Reject gross residuals
        // before exposing a candidate for confirmation. Eight percent of the
        // normalized coordinate range is deliberately a forgiving upper bound:
        // it catches clear misses without demanding laboratory precision.
        const MAX_TARGET_RESIDUAL: f64 = 0.08;
        let has_gross_miss = session.samples.iter().any(|&(x, y, target_x, target_y)| {
            candidate.apply(x, y).is_none_or(|(mapped_x, mapped_y)| {
                (mapped_x - target_x).hypot(mapped_y - target_y) > MAX_TARGET_RESIDUAL
            })
        });
        if has_gross_miss {
            session.samples.clear();
            session.candidate = None;
            session.active_contact = None;
            return Err(TouchscreenCalibrationSessionError::PoorFit);
        }

        session.candidate = Some(candidate);
        Ok(Some(candidate))
    }

    /// Returns the number of accepted target measurements for the active session.
    ///
    /// The count is derived from the session's authoritative sample collection;
    /// callers must not maintain a second progress counter.
    pub fn progress(
        &self,
        device: InputDeviceId,
    ) -> Result<usize, TouchscreenCalibrationSessionError> {
        let session = self
            .sessions
            .get(&device)
            .ok_or(TouchscreenCalibrationSessionError::NotActive)?;
        Ok(session.samples.len())
    }

    /// Reads the provisional result for a confirmation/preview screen.
    pub fn candidate(
        &self,
        device: InputDeviceId,
    ) -> Result<Option<TouchscreenCalibration>, TouchscreenCalibrationSessionError> {
        let session = self
            .sessions
            .get(&device)
            .ok_or(TouchscreenCalibrationSessionError::NotActive)?;
        Ok(session.candidate)
    }

    /// Accepts and returns the candidate to the caller for normal persistence.
    /// The caller must still invoke the compositor's validated persistence path.
    pub fn confirm(
        &mut self,
        device: InputDeviceId,
    ) -> Result<TouchscreenCalibration, TouchscreenCalibrationSessionError> {
        let session = self
            .sessions
            .get(&device)
            .ok_or(TouchscreenCalibrationSessionError::NotActive)?;
        let candidate = session
            .candidate
            .ok_or(TouchscreenCalibrationSessionError::NotReady)?;
        self.sessions.remove(&device);
        Ok(candidate)
    }

    /// Cancels capture and discards every provisional measurement.
    pub fn cancel(&mut self, device: InputDeviceId) -> bool {
        self.sessions.remove(&device).is_some()
    }

    /// Reports whether a guided capture currently owns this touchscreen.
    pub fn is_active(&self, device: InputDeviceId) -> bool {
        self.sessions.contains_key(&device)
    }

    /// Claims the first physical contact for the current calibration target.
    /// Additional simultaneous contacts are rejected until the owner releases.
    pub fn begin_contact(
        &mut self,
        device: InputDeviceId,
        slot: u32,
        measured_x: f64,
        measured_y: f64,
    ) -> Result<bool, TouchscreenCalibrationSessionError> {
        let session = self
            .sessions
            .get_mut(&device)
            .ok_or(TouchscreenCalibrationSessionError::NotActive)?;
        if session.active_contact.is_some() {
            return Ok(false);
        }
        if !measured_x.is_finite()
            || !measured_y.is_finite()
            || !(0.0..=1.0).contains(&measured_x)
            || !(0.0..=1.0).contains(&measured_y)
        {
            return Err(TouchscreenCalibrationSessionError::InvalidMeasurement);
        }
        session.active_contact = Some((slot, measured_x, measured_y));
        Ok(true)
    }

    /// Releases the contact that owns the current guided target.
    pub fn end_contact(&mut self, device: InputDeviceId, slot: u32) -> Option<(f64, f64)> {
        let session = self.sessions.get_mut(&device)?;
        let (owner, x, y) = session.active_contact.take()?;
        if owner != slot {
            session.active_contact = Some((owner, x, y));
            return None;
        }
        Some((x, y))
    }

    /// Cancels an interrupted physical contact without advancing the target.
    pub fn cancel_active_contact(&mut self, device: InputDeviceId) -> bool {
        let Some(session) = self.sessions.get_mut(&device) else {
            return false;
        };
        session.active_contact.take().is_some()
    }

    /// Drops a disconnected device's capture without affecting other devices.
    pub fn remove_device(&mut self, device: InputDeviceId) -> bool {
        self.cancel(device)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchscreen_calibration_session_tests.rs"]
mod tests;
