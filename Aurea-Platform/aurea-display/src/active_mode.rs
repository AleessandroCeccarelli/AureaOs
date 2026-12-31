// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device ownership of mode blobs currently published to physical CRTCs.

use std::collections::HashMap;

use aurea_drm::{DrmCrtcId, DrmDeviceIdentity};
use aurea_kms::KmsModeBlob;

use crate::DisplayTransitionIdentity;

/// One active CRTC mode blob, bound to the device incarnation that created it.
#[derive(Debug)]
pub struct DisplayActiveMode {
    crtc: DrmCrtcId,
    device_generation: u64,
    blob: KmsModeBlob,
}

impl DisplayActiveMode {
    pub const fn crtc(&self) -> DrmCrtcId {
        self.crtc
    }
    pub const fn device_generation(&self) -> u64 {
        self.device_generation
    }
    pub const fn blob(&self) -> &KmsModeBlob {
        &self.blob
    }
    pub fn into_blob(self) -> KmsModeBlob {
        self.blob
    }

    fn try_destroy(self) -> Result<(), aurea_kms::KmsModeBlobDestroyError> {
        self.blob.try_destroy()
    }
}

/// The single owner for active CRTC mode blobs on one DRM device.
/// It is not a route registry: entries are keyed by physical CRTC identity.
#[derive(Debug, Default)]
pub struct DisplayActiveModeOwner {
    modes: HashMap<DrmCrtcId, DisplayActiveMode>,
    retiring: Vec<DisplayActiveMode>,
}

impl DisplayActiveModeOwner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reserves both active-map and retirement-queue capacity before a
    /// coordinated published-resource commit. The conservative retirement
    /// reservation covers the case where every incoming CRTC replaces a mode.
    pub(crate) fn reserve_batch_capacity(
        &mut self,
        additional: usize,
    ) -> Result<(), DisplayActiveModeOwnerError> {
        self.modes
            .try_reserve(additional)
            .map_err(|_| DisplayActiveModeOwnerError::CapacityReservationFailed)?;
        self.retiring
            .try_reserve(additional)
            .map_err(|_| DisplayActiveModeOwnerError::CapacityReservationFailed)?;
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.modes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.modes.is_empty() && self.retiring.is_empty()
    }
    pub fn pending_retirement_count(&self) -> usize {
        self.retiring.len()
    }

    /// Reports whether a failed detached-mode destroy still retains this physical CRTC's guard.
    pub(crate) fn has_pending_retirement_for_crtc(&self, crtc: DrmCrtcId) -> bool {
        self.retiring.iter().any(|mode| mode.crtc == crtc)
    }

    pub(crate) fn has_pending_retirement_for_blob(&self, crtc: DrmCrtcId, blob_id: u64) -> bool {
        self.retiring
            .iter()
            .any(|mode| mode.crtc == crtc && mode.blob.id() == blob_id)
    }

    /// Retries only the exact mode blob retained by a failed detached-mode destroy.
    pub(crate) fn retire_pending_blob(
        &mut self,
        crtc: DrmCrtcId,
        blob_id: u64,
    ) -> Result<(), DisplayModeRetirementError> {
        let Some(index) = self
            .retiring
            .iter()
            .position(|mode| mode.crtc == crtc && mode.blob.id() == blob_id)
        else {
            return Err(DisplayModeRetirementError::validation(
                DisplayActiveModeOwnerError::UnknownCrtc,
                self.retiring.len(),
            ));
        };
        let mode = self.retiring.remove(index);
        let mode_generation = mode.device_generation;
        match mode.try_destroy() {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = error.message().to_owned();
                let blob = error.into_guard();
                self.retiring.insert(
                    index,
                    DisplayActiveMode {
                        crtc,
                        device_generation: mode_generation,
                        blob,
                    },
                );
                Err(DisplayModeRetirementError {
                    message,
                    remaining: self.retiring.len(),
                    retired: 0,
                    guard_retained: true,
                })
            }
        }
    }

    pub fn get(&self, crtc: DrmCrtcId) -> Option<&DisplayActiveMode> {
        self.modes.get(&crtc)
    }

    /// Installs a mode only after the caller has confirmed kernel state.
    /// A pre-existing entry moves into the private retirement queue; it is never dropped.
    pub(crate) fn replace_confirmed(
        &mut self,
        identity: DisplayTransitionIdentity,
        crtc: DrmCrtcId,
        blob: KmsModeBlob,
    ) -> Result<(), (DisplayActiveModeOwnerError, KmsModeBlob)> {
        if blob.device_identity() != identity.device() {
            return Err((DisplayActiveModeOwnerError::DeviceMismatch, blob));
        }
        if blob.device_generation() != identity.device_generation() {
            return Err((DisplayActiveModeOwnerError::GenerationMismatch, blob));
        }
        let previous = self.modes.insert(
            crtc,
            DisplayActiveMode {
                crtc,
                device_generation: identity.device_generation(),
                blob,
            },
        );
        if let Some(previous) = previous {
            self.retiring.push(previous);
        }
        Ok(())
    }

    /// Installs a batch after the published-resource coordinator has
    /// validated all blobs and reserved both owner collections.
    pub(crate) fn replace_prevalidated_batch(
        &mut self,
        identity: DisplayTransitionIdentity,
        entries: Vec<(crate::DisplayTargetRoute, KmsModeBlob)>,
    ) {
        for (route, blob) in entries {
            let previous = self.modes.insert(
                route.crtc,
                DisplayActiveMode {
                    crtc: route.crtc,
                    device_generation: identity.device_generation(),
                    blob,
                },
            );
            if let Some(previous) = previous {
                self.retiring.push(previous);
            }
        }
    }

    /// Installs one validated mode blob per physical CRTC after the
    /// group-aware publication coordinator has reserved owner capacity.
    /// Superseded blobs move into the existing retirement queue.
    pub(crate) fn replace_prevalidated_group_batch(
        &mut self,
        identity: DisplayTransitionIdentity,
        entries: Vec<(DrmCrtcId, KmsModeBlob)>,
    ) {
        for (crtc, blob) in entries {
            let previous = self.modes.insert(
                crtc,
                DisplayActiveMode {
                    crtc,
                    device_generation: identity.device_generation(),
                    blob,
                },
            );
            if let Some(previous) = previous {
                self.retiring.push(previous);
            }
        }
    }

    /// Atomically installs a complete set of confirmed CRTC modes.
    /// All identities and duplicate CRTC keys are validated before the first
    /// active entry is replaced; rejection returns every original blob.
    pub(crate) fn replace_confirmed_batch(
        &mut self,
        identity: DisplayTransitionIdentity,
        entries: Vec<(crate::DisplayTargetRoute, KmsModeBlob)>,
    ) -> Result<
        (),
        (
            DisplayActiveModeOwnerError,
            Vec<(crate::DisplayTargetRoute, KmsModeBlob)>,
        ),
    > {
        let mut seen = std::collections::HashSet::with_capacity(entries.len());
        let mut validation_error = None;
        for (route, blob) in &entries {
            if route.device != identity.device() || blob.device_identity() != identity.device() {
                validation_error = Some(DisplayActiveModeOwnerError::DeviceMismatch);
                break;
            }
            if blob.device_generation() != identity.device_generation() {
                validation_error = Some(DisplayActiveModeOwnerError::GenerationMismatch);
                break;
            }
            if !seen.insert(route.crtc) {
                validation_error = Some(DisplayActiveModeOwnerError::DuplicateCrtc);
                break;
            }
        }
        if let Some(error) = validation_error {
            return Err((error, entries));
        }

        for (route, blob) in entries {
            let previous = self.modes.insert(
                route.crtc,
                DisplayActiveMode {
                    crtc: route.crtc,
                    device_generation: identity.device_generation(),
                    blob,
                },
            );
            if let Some(previous) = previous {
                self.retiring.push(previous);
            }
        }
        Ok(())
    }

    /// Explicitly destroys superseded mode blobs. On failure the exact guard
    /// is restored to this owner and the error remains observable.
    pub fn retire_pending(&mut self) -> Result<usize, DisplayModeRetirementError> {
        let mut retired = 0;
        while let Some(mode) = self.retiring.pop() {
            let crtc = mode.crtc;
            let generation = mode.device_generation;
            match mode.try_destroy() {
                Ok(()) => retired += 1,
                Err(error) => {
                    let message = error.message().to_owned();
                    let blob = error.into_guard();
                    self.retiring.push(DisplayActiveMode {
                        crtc,
                        device_generation: generation,
                        blob,
                    });
                    return Err(DisplayModeRetirementError {
                        message,
                        remaining: self.retiring.len(),
                        retired,
                        guard_retained: true,
                    });
                }
            }
        }
        Ok(retired)
    }

    /// Retries destruction of one mode blob previously transferred to the
    /// retirement queue after a detached-mode destroy failure. Other CRTCs'
    /// retirement entries are left untouched.
    pub(crate) fn retire_pending_for_crtc(
        &mut self,
        crtc: DrmCrtcId,
    ) -> Result<(), DisplayModeRetirementError> {
        let Some(index) = self.retiring.iter().position(|mode| mode.crtc == crtc) else {
            return Err(DisplayModeRetirementError::validation(
                DisplayActiveModeOwnerError::UnknownCrtc,
                self.retiring.len(),
            ));
        };
        let mode = self.retiring.remove(index);
        let mode_generation = mode.device_generation;
        match mode.try_destroy() {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = error.message().to_owned();
                let blob = error.into_guard();
                self.retiring.insert(
                    index,
                    DisplayActiveMode {
                        crtc,
                        device_generation: mode_generation,
                        blob,
                    },
                );
                Err(DisplayModeRetirementError {
                    message,
                    remaining: self.retiring.len(),
                    retired: 0,
                    guard_retained: true,
                })
            }
        }
    }

    /// Transfers a complete set of detached active CRTC modes into the
    /// retained retirement queue before attempting any destruction. This
    /// two-phase boundary ensures one destroy failure cannot lose the
    /// unprocessed detach obligations for other CRTCs in the same batch.
    pub(crate) fn begin_detached_retirement_batch(
        &mut self,
        device: DrmDeviceIdentity,
        generation: u64,
        crtcs: &[DrmCrtcId],
    ) -> Result<Vec<(DrmCrtcId, u64)>, DisplayActiveModeOwnerError> {
        let mut seen = std::collections::HashSet::with_capacity(crtcs.len());
        for crtc in crtcs {
            if !seen.insert(*crtc) {
                return Err(DisplayActiveModeOwnerError::DuplicateCrtc);
            }
            let active = self
                .modes
                .get(crtc)
                .ok_or(DisplayActiveModeOwnerError::UnknownCrtc)?;
            if active.blob.device_identity() != device {
                return Err(DisplayActiveModeOwnerError::DeviceMismatch);
            }
            if active.device_generation != generation
                || active.blob.device_generation() != generation
            {
                return Err(DisplayActiveModeOwnerError::GenerationMismatch);
            }
        }
        self.retiring
            .try_reserve(crtcs.len())
            .map_err(|_| DisplayActiveModeOwnerError::CapacityReservationFailed)?;

        let mut pending = Vec::with_capacity(crtcs.len());
        for crtc in crtcs {
            let mode = self
                .modes
                .remove(crtc)
                .expect("all detached CRTC modes were validated before mutation");
            pending.push((*crtc, mode.blob.id()));
            self.retiring.push(mode);
        }
        Ok(pending)
    }

    /// Destroys a detached active mode blob without transferring its guard
    /// outside the per-device owner. Failed destruction restores the exact
    /// guard to the retirement queue and keeps device close blocked.
    pub(crate) fn retire_detached(
        &mut self,
        device: DrmDeviceIdentity,
        generation: u64,
        crtc: DrmCrtcId,
    ) -> Result<(), DisplayModeRetirementError> {
        let active = self.modes.get(&crtc).ok_or_else(|| {
            DisplayModeRetirementError::validation(
                DisplayActiveModeOwnerError::UnknownCrtc,
                self.retiring.len(),
            )
        })?;
        if active.blob.device_identity() != device {
            return Err(DisplayModeRetirementError::validation(
                DisplayActiveModeOwnerError::DeviceMismatch,
                self.retiring.len(),
            ));
        }
        if active.device_generation != generation || active.blob.device_generation() != generation {
            return Err(DisplayModeRetirementError::validation(
                DisplayActiveModeOwnerError::GenerationMismatch,
                self.retiring.len(),
            ));
        }
        let mode = self.modes.remove(&crtc).ok_or_else(|| {
            DisplayModeRetirementError::validation(
                DisplayActiveModeOwnerError::UnknownCrtc,
                self.retiring.len(),
            )
        })?;
        let mode_generation = mode.device_generation;
        match mode.try_destroy() {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = error.message().to_owned();
                let blob = error.into_guard();
                self.retiring.push(DisplayActiveMode {
                    crtc,
                    device_generation: mode_generation,
                    blob,
                });
                Err(DisplayModeRetirementError {
                    message,
                    remaining: self.retiring.len(),
                    retired: 0,
                    guard_retained: true,
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayActiveModeOwnerError {
    DeviceMismatch,
    GenerationMismatch,
    UnknownCrtc,
    DuplicateCrtc,
    CapacityReservationFailed,
}

impl std::fmt::Display for DisplayActiveModeOwnerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DeviceMismatch => {
                formatter.write_str("active mode blob belongs to another DRM device")
            }
            Self::GenerationMismatch => {
                formatter.write_str("active mode blob belongs to another DRM device generation")
            }
            Self::UnknownCrtc => {
                formatter.write_str("no active mode blob is registered for this CRTC")
            }
            Self::DuplicateCrtc => {
                formatter.write_str("mode batch contains the same physical CRTC more than once")
            }
            Self::CapacityReservationFailed => formatter.write_str(
                "unable to reserve active and retiring mode capacity for a published batch",
            ),
        }
    }
}

impl std::error::Error for DisplayActiveModeOwnerError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayModeRetirementError {
    message: String,
    remaining: usize,
    retired: usize,
    guard_retained: bool,
}

impl DisplayModeRetirementError {
    fn validation(error: DisplayActiveModeOwnerError, remaining: usize) -> Self {
        Self {
            message: error.to_string(),
            remaining,
            retired: 0,
            guard_retained: false,
        }
    }

    pub const fn guard_retained(&self) -> bool {
        self.guard_retained
    }

    pub fn message(&self) -> &str {
        &self.message
    }
    pub const fn remaining(&self) -> usize {
        self.remaining
    }
    pub const fn retired(&self) -> usize {
        self.retired
    }
}

impl std::fmt::Display for DisplayModeRetirementError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "mode blob retirement failed ({} retained, {} retired): {}",
            self.remaining, self.retired, self.message
        )
    }
}

impl std::error::Error for DisplayModeRetirementError {}
