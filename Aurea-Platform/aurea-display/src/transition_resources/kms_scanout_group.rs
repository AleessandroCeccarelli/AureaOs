// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! One physical GBM/KMS scanout resource shared by a logical clone group.

use std::collections::HashSet;

use aurea_drm::DrmNativeModeSelection;
use aurea_kms::{KmsModeBlob, KmsValidatedModeBlobGroup};

use crate::{
    DisplayPreparedKmsFramebuffer, DisplayScanoutGroupMembership, DisplayTransitionIdentity,
};

/// Owns the physical resources for one CRTC and its complete logical membership.
pub struct DisplayPreparedKmsScanoutGroup {
    membership: DisplayScanoutGroupMembership,
    framebuffer: Option<DisplayPreparedKmsFramebuffer>,
    mode_blob_group: Option<KmsValidatedModeBlobGroup>,
}

impl DisplayPreparedKmsScanoutGroup {
    /// Creates a physical owner from one framebuffer and a KMS proof covering
    /// every connector's native selection in the membership.
    pub fn new(
        identity: DisplayTransitionIdentity,
        membership: DisplayScanoutGroupMembership,
        framebuffer: DisplayPreparedKmsFramebuffer,
        mode_blob_group: KmsValidatedModeBlobGroup,
        selections: &[DrmNativeModeSelection],
    ) -> Result<
        Self,
        (
            DisplayPreparedKmsScanoutGroupError,
            DisplayPreparedKmsFramebuffer,
            KmsValidatedModeBlobGroup,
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
                mode_blob_group,
            ));
        }

        let Some(blob) = mode_blob_group.blob() else {
            return Err((
                DisplayPreparedKmsScanoutGroupError::MissingModeBlob,
                framebuffer,
                mode_blob_group,
            ));
        };
        if blob.device_identity() != identity.device() {
            return Err((
                DisplayPreparedKmsScanoutGroupError::ModeBlobDeviceMismatch,
                framebuffer,
                mode_blob_group,
            ));
        }
        if blob.device_generation() != identity.device_generation() {
            return Err((
                DisplayPreparedKmsScanoutGroupError::ModeBlobGenerationMismatch,
                framebuffer,
                mode_blob_group,
            ));
        }

        if selections.len() != membership.member_count()
            || mode_blob_group.selections().len() != selections.len()
            || selections
                .iter()
                .any(|selection| !mode_blob_group.selections().contains(selection))
        {
            return Err((
                DisplayPreparedKmsScanoutGroupError::SelectionCoverageMismatch,
                framebuffer,
                mode_blob_group,
            ));
        }

        let mut seen_connectors = HashSet::with_capacity(selections.len());
        let mut common_discovery_revision = None;
        let mut common_timing = None;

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
                    mode_blob_group,
                ));
            }

            common_discovery_revision = Some(catalog.discovery_revision());
            match common_timing {
                Some(timing) if timing != selection.timing() => {
                    return Err((
                        DisplayPreparedKmsScanoutGroupError::NativeTimingMismatch,
                        framebuffer,
                        mode_blob_group,
                    ));
                }
                None => common_timing = Some(selection.timing()),
                _ => {}
            }
        }

        if seen_connectors.len() != membership.member_count() {
            return Err((
                DisplayPreparedKmsScanoutGroupError::SelectionCoverageMismatch,
                framebuffer,
                mode_blob_group,
            ));
        }

        Ok(Self {
            membership,
            framebuffer: Some(framebuffer),
            mode_blob_group: Some(mode_blob_group),
        })
    }

    pub const fn membership(&self) -> &DisplayScanoutGroupMembership {
        &self.membership
    }

    pub fn framebuffer(&self) -> Option<&DisplayPreparedKmsFramebuffer> {
        self.framebuffer.as_ref()
    }

    pub fn mode_blob(&self) -> Option<&KmsModeBlob> {
        self.mode_blob_group
            .as_ref()
            .and_then(KmsValidatedModeBlobGroup::blob)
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

    pub fn take_mode_blob_group(&mut self) -> Option<KmsValidatedModeBlobGroup> {
        self.mode_blob_group.take()
    }

    pub fn restore_mode_blob_group(
        &mut self,
        mode_blob_group: KmsValidatedModeBlobGroup,
    ) -> Result<(), KmsValidatedModeBlobGroup> {
        if self.mode_blob_group.is_some() {
            return Err(mode_blob_group);
        }
        self.mode_blob_group = Some(mode_blob_group);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPreparedKmsScanoutGroupError {
    GroupIdentityMismatch,
    MissingModeBlob,
    ModeBlobDeviceMismatch,
    ModeBlobGenerationMismatch,
    SelectionCoverageMismatch,
    NativeTimingMismatch,
}

impl std::fmt::Display for DisplayPreparedKmsScanoutGroupError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GroupIdentityMismatch => formatter
                .write_str("prepared physical scanout group belongs to another device incarnation"),
            Self::MissingModeBlob => {
                formatter.write_str("prepared physical scanout group has no live mode blob")
            }
            Self::ModeBlobDeviceMismatch => {
                formatter.write_str("scanout group mode blob belongs to another DRM device")
            }
            Self::ModeBlobGenerationMismatch => formatter
                .write_str("scanout group mode blob belongs to another DRM device generation"),
            Self::SelectionCoverageMismatch => formatter.write_str(
                "native selections do not cover the scanout group's logical members exactly",
            ),
            Self::NativeTimingMismatch => {
                formatter.write_str("clone-group members do not share identical native mode timing")
            }
        }
    }
}

impl std::error::Error for DisplayPreparedKmsScanoutGroupError {}
