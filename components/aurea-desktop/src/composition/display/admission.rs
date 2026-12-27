// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validates DRM discovery candidates against descriptors granted by Session.

use std::{io, path::PathBuf};

use aurea_drm::DrmDeviceIdentity;
use aurea_drm_linux::DrmCardCandidate;
use aurea_session::{SessionDevice, SessionDeviceAccess};

use super::super::session::SessionOwner;

/// A DRM candidate admitted only after its opened descriptor identity matches
/// the read-only discovery observation.
///
/// The token owns a descriptor duplicate; the original libseat registration
/// remains with SessionOwner and must be returned through that same owner.
pub(crate) struct AdmittedDrmDevice {
    candidate: DrmCardCandidate,
    identity: DrmDeviceIdentity,
    descriptor: SessionDevice,
}

impl AdmittedDrmDevice {
    pub(crate) const fn identity(&self) -> DrmDeviceIdentity {
        self.identity
    }

    pub(crate) fn candidate(&self) -> &DrmCardCandidate {
        &self.candidate
    }

    pub(crate) fn descriptor(&self) -> &SessionDevice {
        &self.descriptor
    }

    /// Transfers the discovery evidence, verified identity and Session token
    /// together so composition cannot accidentally discard the identity used
    /// to bind the DRM descriptor.
    pub(crate) fn into_parts(self) -> (DrmCardCandidate, DrmDeviceIdentity, SessionDevice) {
        (self.candidate, self.identity, self.descriptor)
    }
}

/// Opens one discovered candidate through Aurea Session and verifies that the
/// actual opened device is the same kernel device observed by udev.
pub(crate) fn admit_drm_candidate(
    session: &SessionOwner,
    candidate: DrmCardCandidate,
) -> io::Result<AdmittedDrmDevice> {
    let descriptor = session.open_device(candidate.path(), SessionDeviceAccess::ReadWrite)?;
    let actual_identity = match DrmDeviceIdentity::from_fd(&descriptor) {
        Ok(Some(identity)) => identity,
        Ok(None) => {
            return reject_candidate(
                session,
                descriptor,
                candidate.path().to_path_buf(),
                "opened descriptor has no valid DRM device identity",
            );
        }
        Err(error) => {
            return reject_candidate(
                session,
                descriptor,
                candidate.path().to_path_buf(),
                &format!("unable to identify opened DRM descriptor: {error}"),
            );
        }
    };

    if actual_identity != candidate.identity() {
        return reject_candidate(
            session,
            descriptor,
            candidate.path().to_path_buf(),
            &format!(
                "DRM discovery identity changed before admission (discovered {}, opened {})",
                candidate.identity(),
                actual_identity
            ),
        );
    }

    Ok(AdmittedDrmDevice {
        candidate,
        identity: actual_identity,
        descriptor,
    })
}

fn reject_candidate(
    session: &SessionOwner,
    descriptor: SessionDevice,
    path: PathBuf,
    reason: &str,
) -> io::Result<AdmittedDrmDevice> {
    match session.close_device(descriptor) {
        Ok(()) => Err(io::Error::other(format!(
            "rejected DRM candidate {}: {reason}",
            path.display()
        ))),
        Err(close_error) => Err(io::Error::other(format!(
            "rejected DRM candidate {}: {reason}; session registration rollback failed: {close_error}",
            path.display()
        ))),
    }
}
