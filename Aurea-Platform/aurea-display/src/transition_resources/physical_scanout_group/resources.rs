// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ownership boundary for a physical CRTC's prepared scanout resources.

use std::collections::HashSet;

use aurea_drm::{DrmConnectorId, DrmDisplayMode, DrmNativeModeSelection};
use aurea_kms::{KmsModeBlob, KmsValidatedModeBlobGroup};

use crate::{
    DisplayPreparedKmsFramebuffer, DisplayScanoutGroupIdentity, DisplayTransitionIdentity,
};

/// Owns framebuffer and mode-blob resources without depending on logical
/// output IDs or output generations that are assigned during publication.
pub struct DisplayPreparedPhysicalScanoutGroup {
    transition: DisplayTransitionIdentity,
    group: DisplayScanoutGroupIdentity,
    mode: DrmDisplayMode,
    clone_group: Option<u64>,
    connectors: Vec<DrmConnectorId>,
    selections: Vec<DrmNativeModeSelection>,
    framebuffer: Option<DisplayPreparedKmsFramebuffer>,
    mode_blob_group: Option<KmsValidatedModeBlobGroup>,
}

impl DisplayPreparedPhysicalScanoutGroup {
    pub fn new(
        transition: DisplayTransitionIdentity,
        group: DisplayScanoutGroupIdentity,
        mode: DrmDisplayMode,
        clone_group: Option<u64>,
        connectors: &[DrmConnectorId],
        framebuffer: DisplayPreparedKmsFramebuffer,
        mode_blob_group: KmsValidatedModeBlobGroup,
        selections: &[DrmNativeModeSelection],
    ) -> Result<
        Self,
        (
            DisplayPreparedPhysicalScanoutGroupError,
            DisplayPreparedKmsFramebuffer,
            KmsValidatedModeBlobGroup,
        ),
    > {
        let fail = |error, framebuffer, mode_blob_group| Err((error, framebuffer, mode_blob_group));
        if transition.device() != group.device()
            || transition.device_generation() != group.device_generation()
        {
            return fail(
                DisplayPreparedPhysicalScanoutGroupError::IdentityMismatch,
                framebuffer,
                mode_blob_group,
            );
        }
        let Some(blob) = mode_blob_group.blob() else {
            return fail(
                DisplayPreparedPhysicalScanoutGroupError::MissingModeBlob,
                framebuffer,
                mode_blob_group,
            );
        };
        if blob.device_identity() != group.device() {
            return fail(
                DisplayPreparedPhysicalScanoutGroupError::ModeBlobDeviceMismatch,
                framebuffer,
                mode_blob_group,
            );
        }
        if blob.device_generation() != group.device_generation() {
            return fail(
                DisplayPreparedPhysicalScanoutGroupError::ModeBlobGenerationMismatch,
                framebuffer,
                mode_blob_group,
            );
        }

        let mut expected = connectors.to_vec();
        expected.sort_unstable();
        if expected.is_empty()
            || expected.windows(2).any(|pair| pair[0] == pair[1])
            || clone_group == Some(0)
            || (expected.len() > 1 && clone_group.is_none())
        {
            return fail(
                DisplayPreparedPhysicalScanoutGroupError::SelectionCoverageMismatch,
                framebuffer,
                mode_blob_group,
            );
        }
        let mut selected = Vec::with_capacity(selections.len());
        let mut discovery_revision = None;
        let mut timing = None;
        for selection in selections {
            let catalog = selection.catalog();
            if catalog.device() != group.device()
                || catalog.device_generation() != group.device_generation()
                || discovery_revision
                    .is_some_and(|revision| revision != catalog.discovery_revision())
                || selection.width() != mode.width()
                || selection.height() != mode.height()
                || selection.refresh_millihz() != mode.refresh_millihz()
                || mode.native_timing() != Some(selection.timing())
                || !mode_blob_group.selections().contains(selection)
            {
                return fail(
                    DisplayPreparedPhysicalScanoutGroupError::SelectionCoverageMismatch,
                    framebuffer,
                    mode_blob_group,
                );
            }
            if timing.is_some_and(|value| value != selection.timing()) {
                return fail(
                    DisplayPreparedPhysicalScanoutGroupError::NativeTimingMismatch,
                    framebuffer,
                    mode_blob_group,
                );
            }
            discovery_revision = Some(catalog.discovery_revision());
            timing = Some(selection.timing());
            selected.push(catalog.connector());
        }
        selected.sort_unstable();
        if expected.is_empty()
            || expected != selected
            || mode_blob_group.selections().len() != selections.len()
            || selections.is_empty()
        {
            return fail(
                DisplayPreparedPhysicalScanoutGroupError::SelectionCoverageMismatch,
                framebuffer,
                mode_blob_group,
            );
        }
        let unique = selected.iter().copied().collect::<HashSet<_>>();
        if unique.len() != selected.len() {
            return fail(
                DisplayPreparedPhysicalScanoutGroupError::SelectionCoverageMismatch,
                framebuffer,
                mode_blob_group,
            );
        }

        Ok(Self {
            transition,
            group,
            mode,
            clone_group,
            connectors: expected,
            selections: selections.to_vec(),
            framebuffer: Some(framebuffer),
            mode_blob_group: Some(mode_blob_group),
        })
    }

    pub const fn transition(&self) -> DisplayTransitionIdentity {
        self.transition
    }

    pub const fn group(&self) -> DisplayScanoutGroupIdentity {
        self.group
    }

    pub const fn mode(&self) -> DrmDisplayMode {
        self.mode
    }

    pub const fn clone_group(&self) -> Option<u64> {
        self.clone_group
    }

    pub fn connectors(&self) -> &[DrmConnectorId] {
        &self.connectors
    }

    /// Binds the physical owner to the final published logical membership.
    ///
    /// On every failure the original physical owner is returned unchanged,
    /// including both resource guards.
    pub fn bind_membership(
        mut self,
        membership: crate::DisplayScanoutGroupMembership,
    ) -> Result<
        crate::DisplayPreparedKmsScanoutGroup,
        (DisplayPreparedPhysicalScanoutGroupError, Self),
    > {
        let mut membership_connectors = membership
            .members()
            .iter()
            .map(|member| member.connector())
            .collect::<Vec<_>>();
        membership_connectors.sort_unstable();
        if membership.transition() != self.transition
            || membership.group() != self.group
            || membership.mode() != self.mode
            || membership.clone_group() != self.clone_group
            || membership_connectors != self.connectors
        {
            return Err((
                DisplayPreparedPhysicalScanoutGroupError::MembershipMismatch,
                self,
            ));
        }

        let Some(framebuffer) = self.framebuffer.take() else {
            return Err((
                DisplayPreparedPhysicalScanoutGroupError::MissingFramebuffer,
                self,
            ));
        };
        let Some(mode_blob_group) = self.mode_blob_group.take() else {
            self.framebuffer = Some(framebuffer);
            return Err((
                DisplayPreparedPhysicalScanoutGroupError::MissingModeBlob,
                self,
            ));
        };

        match crate::DisplayPreparedKmsScanoutGroup::new(
            self.transition,
            membership,
            framebuffer,
            mode_blob_group,
            &self.selections,
        ) {
            Ok(group) => Ok(group),
            Err((error, framebuffer, mode_blob_group)) => {
                self.framebuffer = Some(framebuffer);
                self.mode_blob_group = Some(mode_blob_group);
                Err((
                    DisplayPreparedPhysicalScanoutGroupError::BoundGroupRejected(error),
                    self,
                ))
            }
        }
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
pub enum DisplayPreparedPhysicalScanoutGroupError {
    IdentityMismatch,
    MissingModeBlob,
    ModeBlobDeviceMismatch,
    ModeBlobGenerationMismatch,
    SelectionCoverageMismatch,
    NativeTimingMismatch,
    MembershipMismatch,
    MissingFramebuffer,
    BoundGroupRejected(crate::DisplayPreparedKmsScanoutGroupError),
}

impl std::fmt::Display for DisplayPreparedPhysicalScanoutGroupError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IdentityMismatch => {
                formatter.write_str("physical scanout group belongs to another device incarnation")
            }
            Self::MissingModeBlob => {
                formatter.write_str("physical scanout group has no live mode blob")
            }
            Self::ModeBlobDeviceMismatch => {
                formatter.write_str("physical scanout mode blob belongs to another DRM device")
            }
            Self::ModeBlobGenerationMismatch => formatter
                .write_str("physical scanout mode blob belongs to another device generation"),
            Self::SelectionCoverageMismatch => formatter
                .write_str("native selections do not cover the physical connector set exactly"),
            Self::NativeTimingMismatch => formatter
                .write_str("physical scanout connectors do not share identical native timing"),
            Self::MembershipMismatch => formatter.write_str(
                "published logical membership does not match the prepared physical target",
            ),
            Self::MissingFramebuffer => {
                formatter.write_str("physical scanout framebuffer guard is unavailable")
            }
            Self::BoundGroupRejected(error) => {
                write!(formatter, "logical membership binding rejected: {error}")
            }
        }
    }
}

impl std::error::Error for DisplayPreparedPhysicalScanoutGroupError {}
