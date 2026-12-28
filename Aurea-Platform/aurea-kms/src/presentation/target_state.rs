// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Physical presentation-target scanout ownership.

use std::collections::HashMap;

use aurea_drm::DrmFramebufferId;

use crate::{KmsFrameError, KmsOutputLifecycle, KmsPresentationTargetId, KmsSubmissionToken};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KmsTargetPresentation {
    pub(super) generation: u64,
    pub(super) crtc_id: u32,
    pub(super) lifecycle: KmsOutputLifecycle,
    pub(super) pending_token: Option<KmsSubmissionToken>,
}

#[derive(Debug, Default)]
pub(super) struct KmsTargetPresentationRegistry {
    targets: HashMap<KmsPresentationTargetId, KmsTargetPresentation>,
}

impl KmsTargetPresentationRegistry {
    pub(super) fn validate_registration(
        &self,
        id: KmsPresentationTargetId,
        generation: u64,
        crtc_id: u32,
        initial_framebuffer: Option<DrmFramebufferId>,
    ) -> Result<(), KmsFrameError> {
        if let Some(active) = self.targets.get(&id) {
            if active.generation != generation || active.crtc_id != crtc_id {
                return Err(KmsFrameError::FrameAlreadyPending);
            }
            if initial_framebuffer.is_some() {
                return Err(KmsFrameError::FrameAlreadyPending);
            }
        }
        Ok(())
    }

    pub(super) fn register(
        &mut self,
        id: KmsPresentationTargetId,
        generation: u64,
        crtc_id: u32,
        initial_framebuffer: Option<DrmFramebufferId>,
    ) -> Result<(), KmsFrameError> {
        self.validate_registration(id, generation, crtc_id, initial_framebuffer)?;
        if self.targets.contains_key(&id) {
            return Ok(());
        }
        self.targets.insert(
            id,
            KmsTargetPresentation {
                generation,
                crtc_id,
                lifecycle: KmsOutputLifecycle::new(initial_framebuffer),
                pending_token: None,
            },
        );
        Ok(())
    }

    pub(super) fn get(&self, id: KmsPresentationTargetId) -> Option<&KmsTargetPresentation> {
        self.targets.get(&id)
    }

    pub(super) fn get_mut(
        &mut self,
        id: KmsPresentationTargetId,
    ) -> Option<&mut KmsTargetPresentation> {
        self.targets.get_mut(&id)
    }

    pub(super) fn remove(&mut self, id: KmsPresentationTargetId) -> Option<KmsTargetPresentation> {
        self.targets.remove(&id)
    }
}
