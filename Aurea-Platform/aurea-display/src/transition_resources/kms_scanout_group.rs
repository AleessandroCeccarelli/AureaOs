// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One physical GBM/KMS scanout resource shared by a logical clone group.

use std::collections::HashSet;

use aurea_drm::DrmNativeModeSelection;
use aurea_kms::KmsModeBlob;

use crate::{
    DisplayPreparedKmsFramebuffer, DisplayScanoutGroupMembership, DisplayTransitionIdentity,
};

/// Owns the physical resources for one CRTC and the complete logical
/// membership snapshot that is allowed to consume them.
///
/// This is deliberately distinct from DisplayPreparedKmsRouteResources:
/// connectors remain logical members, while the framebuffer and mode blob
/// have exactly one owner for the physical CRTC.
pub struct DisplayPreparedKmsScanoutGroup {
    membership: DisplayScanoutGroupMembership,
    framebuffer: Option<DisplayPreparedKmsFramebuffer>,
    mode_blob: Option<KmsModeBlob>,
}

impl DisplayPreparedKmsScanoutGroup {
    /// Creates a physical scanout owner only after every member's native mode
    /// selection has been validated against its own connector-bound catalog.
    ///
    /// The selections must cover the membership exactly once and carry
    /// identical complete native timing. The mode blob must have been created
    /// from one of those exact selections by KMS's validated native-mode path.
    pub fn new(
        identity: DisplayTransitionIdentity,
        membership: DisplayScanoutGroupMembership,
        framebuffer: DisplayPreparedKmsFramebuffer,
        mode_blob: KmsModeBlob,
        selections: &[DrmNativeModeSelection],
    ) -> Result<
        Self,
        (
            DisplayPreparedKmsScanoutGroupError,
            DisplayPreparedKmsFramebuffer,
            KmsModeBlob,
        ),
    > {
        let group = membership.group();
        if membership.transition() != identity
            || group.device() != identity.device()
            || group.device_generation() != identity.device_generation()
        {
            return Err((
                DisplayPreparedKmsScanoutGroupError::GroupIdentityMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        if mode_blob.device_identity() != identity.device() {
            return Err((
                DisplayPreparedKmsScanoutGroupError::ModeBlobDeviceMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        if mode_blob.device_generation() != identity.device_generation() {
            return Err((
                DisplayPreparedKmsScanoutGroupError::ModeBlobGenerationMismatch,
                framebuffer,
                mode_blob,
            ));
        }
        if selections.len() != membership.member_count() {
            return Err((
                DisplayPreparedKmsScanoutGroupError::SelectionCoverageMismatch,
                framebuffer,
                mode_blob,
            ));
        }

        let mut seen_connectors = HashSet::with_capacity(selections.len());
        let mut common_timing = None;
        let mut common_discovery_revision = None;
        let mut blob_selection_found = false;

        for selection in selections {
            let catalog = selection.catalog();
            let connector = catalog.connector();
            if catalog.device() != identity.device()
                || catalog.device_generation() != identity.device_generation()
                || common_discovery_revision
                    .is_some_and(|revision| revision != catalog.discovery_revision())
                || !membership
                    .members()
                    .iter()
                    .any(|member| member.connector() == connector)
                || !seen_connectors.insert(connector)
                || selection.width() != membership.mode().width()
                || selection.height() != membership.mode().height()
                || selection.refresh_millihz() != membership.mode().refresh_millihz()
                || membership.mode().native_timing() != Some(selection.timing())
            {
                return Err((
                    DisplayPreparedKmsScanoutGroupError::SelectionCoverageMismatch,
                    framebuffer,
                    mode_blob,
                ));
            }

            common_discovery_revision = Some(catalog.discovery_revision());

            match common_timing {
                Some(timing) if timing != selection.timing() => {
                    return Err((
                        DisplayPreparedKmsScanoutGroupError::NativeTimingMismatch,
                        framebuffer,
                        mode_blob,
                    ));
                }
                None => common_timing = Some(selection.timing()),
                _ => {}
            }
            blob_selection_found |= mode_blob.native_selection() == Some(*selection);
        }

        if !blob_selection_found {
            return Err((
                DisplayPreparedKmsScanoutGroupError::ModeBlobSelectionMismatch,
                framebuffer,
                mode_blob,
            ));
        }

        Ok(Self {
            membership,
            framebuffer: Some(framebuffer),
            mode_blob: Some(mode_blob),
        })
    }

    pub const fn membership(&self) -> &DisplayScanoutGroupMembership {
        &self.membership
    }

    pub fn framebuffer(&self) -> Option<&DisplayPreparedKmsFramebuffer> {
        self.framebuffer.as_ref()
    }

    pub fn mode_blob(&self) -> Option<&KmsModeBlob> {
        self.mode_blob.as_ref()
    }

    pub fn take_framebuffer(&mut self) -> Option<DisplayPreparedKmsFramebuffer> {
        self.framebuffer.take()
    }

    pub fn restore_framebuffer(
        &mut self,
        framebuffer: DisplayPreparedKmsFramebuffer,
    ) -> Result<(), DisplayPreparedKmsFramebuffer> {
        if self.framebuffer.is_some() {
            return Err(framebuffer);
        }
        self.framebuffer = Some(framebuffer);
        Ok(())
    }

    pub fn take_mode_blob(&mut self) -> Option<KmsModeBlob> {
        self.mode_blob.take()
    }

    pub fn restore_mode_blob(&mut self, mode_blob: KmsModeBlob) -> Result<(), KmsModeBlob> {
        if self.mode_blob.is_some() {
            return Err(mode_blob);
        }
        self.mode_blob = Some(mode_blob);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreparedKmsScanoutGroupError {
    GroupIdentityMismatch,
    ModeBlobDeviceMismatch,
    ModeBlobGenerationMismatch,
    SelectionCoverageMismatch,
    NativeTimingMismatch,
    ModeBlobSelectionMismatch,
}

impl std::fmt::Display for DisplayPreparedKmsScanoutGroupError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GroupIdentityMismatch => formatter.write_str(
                "prepared physical scanout group belongs to another device incarnation",
            ),
            Self::ModeBlobDeviceMismatch => {
                formatter.write_str("scanout group mode blob belongs to another DRM device")
            }
            Self::ModeBlobGenerationMismatch => formatter.write_str(
                "scanout group mode blob belongs to another DRM device generation",
            ),
            Self::SelectionCoverageMismatch => formatter.write_str(
                "native selections do not cover the scanout group's logical members exactly",
            ),
            Self::NativeTimingMismatch => formatter.write_str(
                "clone-group members do not share identical native mode timing",
            ),
            Self::ModeBlobSelectionMismatch => formatter.write_str(
                "scanout group mode blob was not created from one of its validated member selections",
            ),
        }
    }
}

impl std::error::Error for DisplayPreparedKmsScanoutGroupError {}
