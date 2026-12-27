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
    pub const fn crtc(&self) -> DrmCrtcId { self.crtc }
    pub const fn device_generation(&self) -> u64 { self.device_generation }
    pub const fn blob(&self) -> &KmsModeBlob { &self.blob }
    pub fn into_blob(self) -> KmsModeBlob { self.blob }
}

/// The single owner for active CRTC mode blobs on one DRM device.
/// It is not a route registry: entries are keyed by physical CRTC identity.
#[derive(Debug, Default)]
pub struct DisplayActiveModeOwner {
    modes: HashMap<DrmCrtcId, DisplayActiveMode>,
}

impl DisplayActiveModeOwner {
    pub fn new() -> Self { Self::default() }

    pub fn len(&self) -> usize { self.modes.len() }
    pub fn is_empty(&self) -> bool { self.modes.is_empty() }

    pub fn get(&self, crtc: DrmCrtcId) -> Option<&DisplayActiveMode> {
        self.modes.get(&crtc)
    }

    /// Installs a mode only after the caller has confirmed kernel state.
    /// A pre-existing entry is returned intact; it is never silently dropped.
    pub(crate) fn replace_confirmed(
        &mut self,
        identity: DisplayTransitionIdentity,
        crtc: DrmCrtcId,
        blob: KmsModeBlob,
    ) -> Result<Option<DisplayActiveMode>, (DisplayActiveModeOwnerError, KmsModeBlob)> {
        if blob.device_identity() != identity.device() {
            return Err((DisplayActiveModeOwnerError::DeviceMismatch, blob));
        }
        if blob.device_generation() != identity.device_generation() {
            return Err((DisplayActiveModeOwnerError::GenerationMismatch, blob));
        }
        let previous = self.modes.insert(crtc, DisplayActiveMode {
            crtc,
            device_generation: identity.device_generation(),
            blob,
        });
        Ok(previous)
    }

    /// Removes ownership only after the caller has established that the
    /// CRTC no longer references this MODE_ID (confirmed detach or replacement).
    pub(crate) fn take_detached(
        &mut self,
        device: DrmDeviceIdentity,
        generation: u64,
        crtc: DrmCrtcId,
    ) -> Result<DisplayActiveMode, DisplayActiveModeOwnerError> {
        let active = self.modes.get(&crtc)
            .ok_or(DisplayActiveModeOwnerError::UnknownCrtc)?;
        if active.blob.device_identity() != device {
            return Err(DisplayActiveModeOwnerError::DeviceMismatch);
        }
        if active.device_generation != generation
            || active.blob.device_generation() != generation
        {
            return Err(DisplayActiveModeOwnerError::GenerationMismatch);
        }
        self.modes.remove(&crtc).ok_or(DisplayActiveModeOwnerError::UnknownCrtc)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayActiveModeOwnerError {
    DeviceMismatch,
    GenerationMismatch,
    UnknownCrtc,
}

impl std::fmt::Display for DisplayActiveModeOwnerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DeviceMismatch => formatter.write_str("active mode blob belongs to another DRM device"),
            Self::GenerationMismatch => formatter.write_str("active mode blob belongs to another DRM device generation"),
            Self::UnknownCrtc => formatter.write_str("no active mode blob is registered for this CRTC"),
        }
    }
}

impl std::error::Error for DisplayActiveModeOwnerError {}
