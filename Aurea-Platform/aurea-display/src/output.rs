// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable logical monitor/output identity and current kernel assignment.

use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDeviceIdentity};
use aurea_desktop_api::display::{DisplayId, DisplayIdentityEvidence, DisplayIdentityMatch, DisplayIdentityResolver};
use aurea_kms::{KmsActiveOutputGeneration, KmsGenerationAuthority, KmsGenerationError};
use std::{collections::HashMap, error::Error, fmt, num::NonZeroU128};

/// Stable AureaOS identity for a logical monitor/output, independent of
/// connector and CRTC kernel object identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DisplayOutputId(NonZeroU128);

impl DisplayOutputId {
    pub const fn from_raw(raw: u128) -> Option<Self> { match NonZeroU128::new(raw) { Some(value) => Some(Self(value)), None => None } }
    pub const fn raw(self) -> u128 { self.0.get() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayOutput {
    id: DisplayOutputId,
    device: DrmDeviceIdentity,
    connector: DrmConnectorId,
    crtc: DrmCrtcId,
    generation: u64,
    identity: DisplayIdentityEvidence,
}
impl DisplayOutput {
    pub const fn id(&self) -> DisplayOutputId { self.id }
    pub const fn device(&self) -> DrmDeviceIdentity { self.device }
    pub const fn connector(&self) -> DrmConnectorId { self.connector }
    pub const fn crtc(&self) -> DrmCrtcId { self.crtc }
    pub const fn generation(&self) -> u64 { self.generation }
    pub fn identity_evidence(&self) -> &DisplayIdentityEvidence { &self.identity }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayOutputError {
    IdentityExhausted,
    OutputAlreadyActive(DisplayOutputId),
    UnknownOutput(DisplayOutputId),
    GenerationMismatch { expected: u64, actual: u64 },
    Generation(KmsGenerationError),
}
impl fmt::Display for DisplayOutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentityExhausted => f.write_str("Display output identity space exhausted"),
            Self::OutputAlreadyActive(id) => write!(f, "Display output is already active: {}", id.raw()),
            Self::UnknownOutput(id) => write!(f, "Unknown Display output: {}", id.raw()),
            Self::GenerationMismatch { expected, actual } => write!(f, "Output generation mismatch: expected {expected}, got {actual}"),
            Self::Generation(error) => write!(f, "KMS generation error: {error:?}"),
        }
    }
}
impl Error for DisplayOutputError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayOutputIdAllocator { next: Option<NonZeroU128> }
impl Default for DisplayOutputIdAllocator {
    fn default() -> Self { Self { next: NonZeroU128::new(1) } }
}
impl DisplayOutputIdAllocator {
    pub fn allocate(&mut self) -> Result<DisplayOutputId, DisplayOutputError> {
        let current = self.next.ok_or(DisplayOutputError::IdentityExhausted)?;
        self.next = current.get().checked_add(1).and_then(NonZeroU128::new);
        Ok(DisplayOutputId(current))
    }
}

/// Display-owned mapping from logical outputs to current connector/CRTC
/// assignments. The generation authority belongs to the owning device.
#[derive(Debug, Default)]
pub struct DisplayOutputRegistry {
    ids: DisplayOutputIdAllocator,
    outputs: HashMap<DisplayOutputId, DisplayOutput>,
}
impl DisplayOutputRegistry {
    pub fn new() -> Self { Self::default() }

    pub(crate) fn register(&mut self, device: DrmDeviceIdentity, connector: DrmConnectorId, crtc: DrmCrtcId, identity: DisplayIdentityEvidence, generations: &mut KmsGenerationAuthority) -> Result<DisplayOutput, DisplayOutputError> {
        let id = self.ids.allocate()?;
        let active: KmsActiveOutputGeneration = generations.register_output(id.raw(), crtc.raw()).map_err(DisplayOutputError::Generation)?;
        let output = DisplayOutput { id, device, connector, crtc, generation: active.generation, identity };
        self.outputs.insert(id, output);
        Ok(output)
    }

    /// Retire only after scanout is disabled and framebuffer/resource
    /// ownership has been resolved by the caller.
    pub(crate) fn retire(&mut self, id: DisplayOutputId, generation: u64, generations: &mut KmsGenerationAuthority) -> Result<DisplayOutput, DisplayOutputError> {
        let output = self.outputs.get(&id).cloned().ok_or(DisplayOutputError::UnknownOutput(id))?;
        if output.generation != generation {
            return Err(DisplayOutputError::GenerationMismatch { expected: output.generation, actual: generation });
        }
        generations.retire_output(id.raw(), generation).map_err(DisplayOutputError::Generation)?;
        self.outputs.remove(&id);
        Ok(output)
    }

    /// Resolves a remembered physical monitor against every currently active
    /// output across all registered DRM devices. Duplicate serial-qualified
    /// identities remain ambiguous; connector paths never override that rule.
    pub fn resolve_physical_identity(&self, remembered: &DisplayIdentityEvidence) -> DisplayIdentityMatch {
        let current: Vec<(DisplayId, DisplayIdentityEvidence)> = self.outputs.values()
            .map(|output| (DisplayId(output.id.raw()), output.identity.clone()))
            .collect();
        DisplayIdentityResolver::resolve(remembered, &current)
    }

    pub fn get(&self, id: DisplayOutputId) -> Option<&DisplayOutput> { self.outputs.get(&id) }
    pub fn iter(&self) -> impl Iterator<Item = &DisplayOutput> { self.outputs.values() }
    pub fn len(&self) -> usize { self.outputs.len() }
    pub fn is_empty(&self) -> bool { self.outputs.is_empty() }
}
