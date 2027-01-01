// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable logical monitor/output identity and current kernel assignment.

use aurea_desktop_api::display::{
    DisplayId, DisplayIdentityEvidence, DisplayIdentityMatch, DisplayIdentityResolver,
};
use aurea_drm::{DrmConnectorId, DrmCrtcId, DrmDeviceIdentity, DrmDisplayMode};
use aurea_kms::{
    KmsActiveOutputGeneration, KmsGenerationAuthority, KmsGenerationError, KmsPresentationTargetId,
};
use std::{collections::HashMap, error::Error, fmt, num::NonZeroU128};

/// Stable AureaOS identity for a logical monitor/output, independent of
/// connector and CRTC kernel object identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DisplayOutputId(NonZeroU128);

impl DisplayOutputId {
    pub const fn from_raw(raw: u128) -> Option<Self> {
        match NonZeroU128::new(raw) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }
    pub const fn raw(self) -> u128 {
        self.0.get()
    }
}

/// Complete active route metadata required to compare future topology
/// observations without guessing whether a mode or encoder changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayOutputRoute {
    pub encoder_id: u32,
    pub mode: DrmDisplayMode,
    pub clone_group: Option<u64>,
}

/// Unpublished logical output description consumed by an atomic registry batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayOutputRegistration {
    pub device: DrmDeviceIdentity,
    pub connector: DrmConnectorId,
    pub crtc: DrmCrtcId,
    pub identity: DisplayIdentityEvidence,
    pub route: Option<DisplayOutputRoute>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayOutput {
    id: DisplayOutputId,
    device: DrmDeviceIdentity,
    connector: DrmConnectorId,
    crtc: DrmCrtcId,
    generation: u64,
    presentation_target: KmsPresentationTargetId,
    presentation_target_generation: u64,
    identity: DisplayIdentityEvidence,
    route: Option<DisplayOutputRoute>,
}
impl DisplayOutput {
    pub const fn id(&self) -> DisplayOutputId {
        self.id
    }
    pub const fn device(&self) -> DrmDeviceIdentity {
        self.device
    }
    pub const fn connector(&self) -> DrmConnectorId {
        self.connector
    }
    pub const fn crtc(&self) -> DrmCrtcId {
        self.crtc
    }
    pub const fn generation(&self) -> u64 {
        self.generation
    }
    /// Presentation lifecycle owner for this connector route.
    pub const fn presentation_target(&self) -> KmsPresentationTargetId {
        self.presentation_target
    }
    pub const fn presentation_target_generation(&self) -> u64 {
        self.presentation_target_generation
    }
    pub fn identity_evidence(&self) -> &DisplayIdentityEvidence {
        &self.identity
    }
    pub const fn route(&self) -> Option<DisplayOutputRoute> {
        self.route
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayOutputError {
    IdentityExhausted,
    InvalidCloneGroup,
    DuplicateConnector {
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    },
    RegistrationDeviceMismatch {
        expected: DrmDeviceIdentity,
        actual: DrmDeviceIdentity,
    },
    OutputAlreadyActive(DisplayOutputId),
    UnknownOutput(DisplayOutputId),
    GenerationMismatch {
        expected: u64,
        actual: u64,
    },
    PreparedBatchStale,
    RevisionExhausted,
    Generation(KmsGenerationError),
}
impl fmt::Display for DisplayOutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentityExhausted => f.write_str("Display output identity space exhausted"),
            Self::InvalidCloneGroup => f.write_str("Display output clone group zero is reserved"),
            Self::DuplicateConnector { device, connector } => write!(
                f,
                "Display connector {} is already assigned on device {device}",
                connector.raw()
            ),
            Self::RegistrationDeviceMismatch { expected, actual } => write!(
                f,
                "Display registration device mismatch: expected {expected}, got {actual}"
            ),
            Self::OutputAlreadyActive(id) => {
                write!(f, "Display output is already active: {}", id.raw())
            }
            Self::UnknownOutput(id) => write!(f, "Unknown Display output: {}", id.raw()),
            Self::GenerationMismatch { expected, actual } => write!(
                f,
                "Output generation mismatch: expected {expected}, got {actual}"
            ),
            Self::PreparedBatchStale => f.write_str("Prepared Display output batch is stale"),
            Self::RevisionExhausted => {
                f.write_str("Display output registry revision space is exhausted")
            }
            Self::Generation(error) => write!(f, "KMS generation error: {error:?}"),
        }
    }
}
impl Error for DisplayOutputError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayOutputIdAllocator {
    next: Option<NonZeroU128>,
}
impl Default for DisplayOutputIdAllocator {
    fn default() -> Self {
        Self {
            next: NonZeroU128::new(1),
        }
    }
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
#[derive(Debug)]
pub struct DisplayOutputRegistry {
    ids: DisplayOutputIdAllocator,
    outputs: HashMap<DisplayOutputId, DisplayOutput>,
    next_presentation_target: Option<NonZeroU128>,
    revision: u64,
}

impl Default for DisplayOutputRegistry {
    fn default() -> Self {
        Self {
            ids: DisplayOutputIdAllocator::default(),
            outputs: HashMap::new(),
            next_presentation_target: NonZeroU128::new(1),
            revision: 0,
        }
    }
}

/// Validated, unpublished output registrations. The staged allocator and
/// registry revision prevent IDs from being consumed by an aborted/stale plan.
#[derive(Debug)]
pub struct DisplayPreparedOutputBatch {
    base_revision: u64,
    staged_ids: DisplayOutputIdAllocator,
    staged_presentation_target: Option<NonZeroU128>,
    entries: Vec<(
        DisplayOutputId,
        KmsPresentationTargetId,
        DisplayOutputRegistration,
    )>,
    existing_target_generations: HashMap<KmsPresentationTargetId, (u64, u32)>,
}
impl DisplayPreparedOutputBatch {
    pub(crate) fn generation_inputs(&self) -> Vec<(u128, u32)> {
        self.entries
            .iter()
            .map(|(id, _, registration)| (id.raw(), registration.crtc.raw()))
            .collect()
    }
    pub(crate) fn presentation_target_inputs(&self) -> Vec<(KmsPresentationTargetId, u32)> {
        let mut by_target = HashMap::with_capacity(self.entries.len());
        for (_, target, registration) in &self.entries {
            if !self.existing_target_generations.contains_key(target) {
                by_target.entry(*target).or_insert(registration.crtc.raw());
            }
        }
        let mut targets = by_target.into_iter().collect::<Vec<_>>();
        targets.sort_by_key(|(target, _)| target.raw());
        targets
    }

    /// Builds KMS connector-to-target bindings from the exact generations
    /// committed for this prepared batch. Returns None if either generation
    /// set does not correspond to this batch.
    pub(crate) fn presentation_bindings(
        &self,
        active_outputs: &[KmsActiveOutputGeneration],
        active_targets: &[aurea_kms::KmsActivePresentationTargetGeneration],
    ) -> Option<Vec<(u128, u64, KmsPresentationTargetId, u64, u32)>> {
        if active_outputs.len() != self.entries.len() {
            return None;
        }
        let mut target_generations = self.existing_target_generations.clone();
        for target in active_targets {
            if target_generations
                .insert(target.target_id, (target.generation, target.crtc_id))
                .is_some()
            {
                return None;
            }
        }
        let mut bindings = Vec::with_capacity(self.entries.len());
        for ((id, target, registration), output_generation) in
            self.entries.iter().zip(active_outputs)
        {
            if output_generation.output_id != id.raw()
                || output_generation.crtc_id != registration.crtc.raw()
            {
                return None;
            }
            let (target_generation, target_crtc) = target_generations.get(target).copied()?;
            if target_crtc != registration.crtc.raw() {
                return None;
            }
            bindings.push((
                id.raw(),
                output_generation.generation,
                *target,
                target_generation,
                registration.crtc.raw(),
            ));
        }
        Some(bindings)
    }

    pub(crate) fn is_current(&self, registry: &DisplayOutputRegistry) -> bool {
        self.base_revision == registry.revision
    }
}

impl DisplayOutputRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Monotonic revision of the published logical output inventory.
    ///
    /// Transition plans capture this value and must revalidate it before
    /// reserving a per-device transition slot.
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn register(
        &mut self,
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
        identity: DisplayIdentityEvidence,
        generations: &mut KmsGenerationAuthority,
    ) -> Result<DisplayOutput, DisplayOutputError> {
        self.register_with_route(device, connector, crtc, identity, None, generations)
    }

    pub(crate) fn register_with_route(
        &mut self,
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
        crtc: DrmCrtcId,
        identity: DisplayIdentityEvidence,
        route: Option<DisplayOutputRoute>,
        generations: &mut KmsGenerationAuthority,
    ) -> Result<DisplayOutput, DisplayOutputError> {
        if route.is_some_and(|route| route.clone_group == Some(0)) {
            return Err(DisplayOutputError::InvalidCloneGroup);
        }
        let id = self.ids.allocate()?;
        let target_raw = self
            .next_presentation_target
            .ok_or(DisplayOutputError::IdentityExhausted)?;
        let next_target = target_raw.get().checked_add(1).and_then(NonZeroU128::new);
        let presentation_target = KmsPresentationTargetId::from_raw(target_raw.get())
            .ok_or(DisplayOutputError::IdentityExhausted)?;
        let active: KmsActiveOutputGeneration = generations
            .register_output(id.raw(), crtc.raw())
            .map_err(DisplayOutputError::Generation)?;
        let active_target =
            match generations.register_presentation_target(presentation_target, crtc.raw()) {
                Ok(target) => target,
                Err(error) => {
                    generations
                        .retire_output(id.raw(), active.generation)
                        .map_err(DisplayOutputError::Generation)?;
                    return Err(DisplayOutputError::Generation(error));
                }
            };
        let output = DisplayOutput {
            id,
            device,
            connector,
            crtc,
            generation: active.generation,
            presentation_target,
            presentation_target_generation: active_target.generation,
            identity,
            route,
        };
        self.next_presentation_target = next_target;
        self.outputs.insert(id, output.clone());
        Ok(output)
    }

    /// Validates registrations and reserves logical IDs privately. No public
    /// registry or generation state is mutated by preparation.
    pub fn prepare_batch(
        &self,
        expected_device: DrmDeviceIdentity,
        registrations: Vec<DisplayOutputRegistration>,
    ) -> Result<DisplayPreparedOutputBatch, DisplayOutputError> {
        use std::collections::HashSet;
        let mut seen_connectors = HashSet::with_capacity(registrations.len());
        for registration in &registrations {
            if registration.device != expected_device {
                return Err(DisplayOutputError::RegistrationDeviceMismatch {
                    expected: expected_device,
                    actual: registration.device,
                });
            }
            if registration
                .route
                .is_some_and(|route| route.clone_group == Some(0))
            {
                return Err(DisplayOutputError::InvalidCloneGroup);
            }
            let key = (registration.device, registration.connector);
            if !seen_connectors.insert(key)
                || self.outputs.values().any(|output| {
                    output.device() == registration.device
                        && output.connector() == registration.connector
                })
            {
                return Err(DisplayOutputError::DuplicateConnector {
                    device: registration.device,
                    connector: registration.connector,
                });
            }
        }
        let mut staged_ids = self.ids;
        let mut staged_presentation_target = self.next_presentation_target;
        let mut target_by_crtc = HashMap::<DrmCrtcId, KmsPresentationTargetId>::new();
        let mut existing_target_generations = HashMap::<KmsPresentationTargetId, (u64, u32)>::new();
        for output in self
            .outputs
            .values()
            .filter(|output| output.device() == expected_device)
        {
            match target_by_crtc.insert(output.crtc(), output.presentation_target()) {
                Some(target) if target != output.presentation_target() => {
                    return Err(DisplayOutputError::PreparedBatchStale);
                }
                _ => {}
            }
            existing_target_generations.insert(
                output.presentation_target(),
                (output.presentation_target_generation(), output.crtc().raw()),
            );
        }
        let mut entries = Vec::with_capacity(registrations.len());
        for registration in registrations {
            let id = staged_ids.allocate()?;
            let target = if let Some(target) = target_by_crtc.get(&registration.crtc) {
                *target
            } else {
                let raw =
                    staged_presentation_target.ok_or(DisplayOutputError::IdentityExhausted)?;
                staged_presentation_target = raw.get().checked_add(1).and_then(NonZeroU128::new);
                let target = KmsPresentationTargetId::from_raw(raw.get())
                    .ok_or(DisplayOutputError::IdentityExhausted)?;
                target_by_crtc.insert(registration.crtc, target);
                target
            };
            entries.push((id, target, registration));
        }
        Ok(DisplayPreparedOutputBatch {
            base_revision: self.revision,
            staged_ids,
            staged_presentation_target,
            entries,
            existing_target_generations,
        })
    }

    /// Commits a prepared batch after rechecking its registry revision.
    /// Generation authority validation remains all-or-nothing; publication
    /// follows only after generation registration succeeds.
    pub fn commit_prepared_batch(
        &mut self,
        prepared: DisplayPreparedOutputBatch,
        generations: &mut KmsGenerationAuthority,
    ) -> Result<Vec<DisplayOutput>, DisplayOutputError> {
        if prepared.base_revision != self.revision {
            return Err(DisplayOutputError::PreparedBatchStale);
        }
        let generation_inputs = prepared.generation_inputs();
        let active = generations
            .register_outputs_batch(&generation_inputs)
            .map_err(DisplayOutputError::Generation)?;
        let target_inputs = prepared.presentation_target_inputs();
        let active_targets = match generations.register_presentation_targets_batch(&target_inputs) {
            Ok(targets) => targets,
            Err(error) => {
                for output in &active {
                    generations
                        .retire_output(output.output_id, output.generation)
                        .map_err(DisplayOutputError::Generation)?;
                }
                return Err(DisplayOutputError::Generation(error));
            }
        };
        match self.publish_prepared_batch(prepared, active.clone(), active_targets.clone()) {
            Ok(outputs) => Ok(outputs),
            Err(error) => {
                for target in &active_targets {
                    generations
                        .retire_presentation_target(target.target_id, target.generation)
                        .map_err(DisplayOutputError::Generation)?;
                }
                for output in &active {
                    generations
                        .retire_output(output.output_id, output.generation)
                        .map_err(DisplayOutputError::Generation)?;
                }
                Err(error)
            }
        }
    }

    /// Publishes an already generation-committed batch. The caller must
    /// validate the revision immediately before committing the generation set.
    pub(crate) fn publish_prepared_batch(
        &mut self,
        prepared: DisplayPreparedOutputBatch,
        active: Vec<KmsActiveOutputGeneration>,
        active_targets: Vec<aurea_kms::KmsActivePresentationTargetGeneration>,
    ) -> Result<Vec<DisplayOutput>, DisplayOutputError> {
        if prepared.base_revision != self.revision || active.len() != prepared.entries.len() {
            return Err(DisplayOutputError::PreparedBatchStale);
        }
        let next_revision = if prepared.entries.is_empty() {
            self.revision
        } else {
            self.revision
                .checked_add(1)
                .ok_or(DisplayOutputError::RevisionExhausted)?
        };
        for ((id, _, registration), generation) in prepared.entries.iter().zip(&active) {
            if generation.output_id != id.raw() || generation.crtc_id != registration.crtc.raw() {
                return Err(DisplayOutputError::PreparedBatchStale);
            }
        }
        let mut target_generations = prepared.existing_target_generations.clone();
        for target in active_targets {
            if target_generations
                .insert(target.target_id, (target.generation, target.crtc_id))
                .is_some()
            {
                return Err(DisplayOutputError::PreparedBatchStale);
            }
        }
        let expected_targets = prepared.presentation_target_inputs();
        if target_generations.len()
            != expected_targets.len() + prepared.existing_target_generations.len()
            || expected_targets.iter().any(|(target, crtc)| {
                target_generations
                    .get(target)
                    .is_none_or(|(_, actual_crtc)| actual_crtc != crtc)
            })
            || prepared
                .existing_target_generations
                .iter()
                .any(|(target, (generation, crtc))| {
                    target_generations.get(target) != Some(&(*generation, *crtc))
                })
        {
            return Err(DisplayOutputError::PreparedBatchStale);
        }
        let mut outputs = Vec::with_capacity(prepared.entries.len());
        for ((id, presentation_target, registration), active_generation) in
            prepared.entries.into_iter().zip(active)
        {
            let output = DisplayOutput {
                id,
                device: registration.device,
                connector: registration.connector,
                crtc: registration.crtc,
                generation: active_generation.generation,
                presentation_target,
                presentation_target_generation: target_generations[&presentation_target].0,
                identity: registration.identity,
                route: registration.route,
            };
            self.outputs.insert(id, output.clone());
            outputs.push(output);
        }
        self.ids = prepared.staged_ids;
        self.next_presentation_target = prepared.staged_presentation_target;
        self.revision = next_revision;
        Ok(outputs)
    }

    /// Compatibility convenience for callers that do not need an explicit
    /// preparation boundary.
    pub fn register_batch(
        &mut self,
        expected_device: DrmDeviceIdentity,
        registrations: Vec<DisplayOutputRegistration>,
        generations: &mut KmsGenerationAuthority,
    ) -> Result<Vec<DisplayOutput>, DisplayOutputError> {
        let prepared = self.prepare_batch(expected_device, registrations)?;
        self.commit_prepared_batch(prepared, generations)
    }

    /// Retire only after scanout is disabled and framebuffer/resource
    /// ownership has been resolved by the caller.
    pub(crate) fn retire(
        &mut self,
        id: DisplayOutputId,
        generation: u64,
        generations: &mut KmsGenerationAuthority,
    ) -> Result<DisplayOutput, DisplayOutputError> {
        let output = self
            .outputs
            .get(&id)
            .cloned()
            .ok_or(DisplayOutputError::UnknownOutput(id))?;
        if output.generation != generation {
            return Err(DisplayOutputError::GenerationMismatch {
                expected: output.generation,
                actual: generation,
            });
        }
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(DisplayOutputError::RevisionExhausted)?;
        let is_last_target_member = self.outputs.values().all(|member| {
            member.id() == id || member.presentation_target() != output.presentation_target()
        });
        // Preflight both generation owners before mutating either one. The
        // registry is serialized, but this keeps a stale output or target
        // authority from leaving a half-retired logical output behind.
        generations
            .validate_retire_outputs_batch(&[(id.raw(), generation, output.crtc().raw())])
            .map_err(DisplayOutputError::Generation)?;
        if is_last_target_member {
            generations
                .validate_retire_presentation_targets_batch(&[(
                    output.presentation_target(),
                    output.presentation_target_generation(),
                )])
                .map_err(DisplayOutputError::Generation)?;
        }
        generations
            .retire_output(id.raw(), generation)
            .map_err(DisplayOutputError::Generation)?;
        if is_last_target_member {
            generations
                .retire_presentation_target(
                    output.presentation_target(),
                    output.presentation_target_generation(),
                )
                .map_err(DisplayOutputError::Generation)?;
        }
        self.outputs.remove(&id);
        self.revision = next_revision;
        Ok(output)
    }

    /// Retires a complete set of logical outputs after their shared physical
    /// presentation targets have been detached and their resources destroyed.
    ///
    /// Every selected target must be represented completely: partial retirement
    /// of a shared target would invalidate its generation while another logical
    /// output still refers to it. All output and target generations are
    /// preflighted before either authority or this registry is mutated.
    pub(crate) fn retire_batch(
        &mut self,
        selected: &[(DisplayOutputId, u64)],
        generations: &mut KmsGenerationAuthority,
    ) -> Result<Vec<DisplayOutput>, DisplayOutputError> {
        use std::collections::HashSet;

        if selected.is_empty() {
            return Ok(Vec::new());
        }

        let mut selected_ids = HashSet::with_capacity(selected.len());
        let mut retired = Vec::with_capacity(selected.len());
        let mut output_generations = Vec::with_capacity(selected.len());
        let mut target_generations = HashMap::with_capacity(selected.len());

        for (id, generation) in selected.iter().copied() {
            if !selected_ids.insert(id) {
                return Err(DisplayOutputError::PreparedBatchStale);
            }
            let output = self
                .outputs
                .get(&id)
                .cloned()
                .ok_or(DisplayOutputError::UnknownOutput(id))?;
            if output.generation() != generation {
                return Err(DisplayOutputError::GenerationMismatch {
                    expected: output.generation(),
                    actual: generation,
                });
            }
            output_generations.push((id.raw(), generation, output.crtc().raw()));
            match target_generations
                .get(&output.presentation_target())
                .copied()
            {
                Some((generation, crtc))
                    if generation != output.presentation_target_generation()
                        || crtc != output.crtc().raw() =>
                {
                    return Err(DisplayOutputError::PreparedBatchStale);
                }
                Some(_) => {}
                None => {
                    target_generations.insert(
                        output.presentation_target(),
                        (output.presentation_target_generation(), output.crtc().raw()),
                    );
                }
            }
            retired.push(output);
        }

        for output in &retired {
            if self.outputs.values().any(|member| {
                member.presentation_target() == output.presentation_target()
                    && !selected_ids.contains(&member.id())
            }) {
                return Err(DisplayOutputError::PreparedBatchStale);
            }
        }

        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(DisplayOutputError::RevisionExhausted)?;
        let mut target_inputs = target_generations
            .into_iter()
            .map(|(target, (generation, _crtc))| (target, generation))
            .collect::<Vec<_>>();
        target_inputs.sort_by_key(|(target, _)| target.raw());

        generations
            .validate_retire_outputs_batch(&output_generations)
            .map_err(DisplayOutputError::Generation)?;
        generations
            .validate_retire_presentation_targets_batch(&target_inputs)
            .map_err(DisplayOutputError::Generation)?;

        // Both generation sets have been validated against the same serialized
        // owner state. No fallible validation remains between these commits.
        generations
            .retire_outputs_batch(&output_generations)
            .map_err(DisplayOutputError::Generation)?;
        generations
            .retire_presentation_targets_batch(&target_inputs)
            .map_err(DisplayOutputError::Generation)?;

        for (id, _) in selected {
            self.outputs.remove(id);
        }
        self.revision = next_revision;
        Ok(retired)
    }

    /// Resolves a remembered physical monitor against every currently active
    /// output across all registered DRM devices. Duplicate serial-qualified
    /// identities remain ambiguous; connector paths never override that rule.
    pub fn resolve_physical_identity(
        &self,
        remembered: &DisplayIdentityEvidence,
    ) -> DisplayIdentityMatch {
        let current: Vec<(DisplayId, DisplayIdentityEvidence)> = self
            .outputs
            .values()
            .map(|output| (DisplayId(output.id.raw()), output.identity.clone()))
            .collect();
        DisplayIdentityResolver::resolve(remembered, &current)
    }

    /// Returns all connector outputs currently referencing one presentation target.
    pub fn presentation_target_members(
        &self,
        target: KmsPresentationTargetId,
    ) -> impl Iterator<Item = &DisplayOutput> {
        self.outputs
            .values()
            .filter(move |output| output.presentation_target() == target)
    }

    /// Resolves the currently published logical output for one exact DRM
    /// device/connector pair. Connector IDs are device-scoped, so a connector
    /// number alone is never sufficient to identify an output.
    pub fn get_by_connector(
        &self,
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    ) -> Option<&DisplayOutput> {
        self.outputs
            .values()
            .find(|output| output.device() == device && output.connector() == connector)
    }

    /// Returns the public runtime display identity only for an output that is
    /// already published in this registry. New/unpublished connectors receive
    /// no provisional DisplayId from discovery.
    pub fn display_id_for_connector(
        &self,
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    ) -> Option<DisplayId> {
        self.get_by_connector(device, connector)
            .map(|output| DisplayId(output.id().raw()))
    }

    /// Returns the active logical output identity and its current generation
    /// as one registry-backed observation. Callers that need to bind a
    /// descriptor to a live output can validate both values without exposing
    /// registry internals or relying on connector IDs outside their device.
    pub fn active_identity_for_connector(
        &self,
        device: DrmDeviceIdentity,
        connector: DrmConnectorId,
    ) -> Option<(DisplayId, u64)> {
        self.get_by_connector(device, connector)
            .map(|output| (DisplayId(output.id().raw()), output.generation()))
    }

    pub fn get(&self, id: DisplayOutputId) -> Option<&DisplayOutput> {
        self.outputs.get(&id)
    }
    pub fn iter(&self) -> impl Iterator<Item = &DisplayOutput> {
        self.outputs.values()
    }
    pub fn len(&self) -> usize {
        self.outputs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.outputs.is_empty()
    }
}

#[cfg(test)]
#[path = "../tests/unit/output_tests.rs"]
mod tests;
