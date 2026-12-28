// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The validated set of published outputs and the changes between sets.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    description::{OutputDescriptionError, WaylandOutputDescription, WaylandOutputId},
    limits::MAX_WAYLAND_OUTPUTS,
};

/// Why a published list was refused. A refused list changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputRegistryError {
    TooManyOutputs,
    DuplicateId,
    DuplicateName,
    Invalid(OutputDescriptionError),
}

/// What changed between two published lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutputChanges {
    pub added: Vec<WaylandOutputId>,
    pub updated: Vec<WaylandOutputId>,
    pub removed: Vec<WaylandOutputId>,
}

impl OutputChanges {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.updated.is_empty() && self.removed.is_empty()
    }
}

#[derive(Debug, Default)]
pub struct OutputRegistry {
    outputs: BTreeMap<WaylandOutputId, WaylandOutputDescription>,
}

impl OutputRegistry {
    /// Replaces the set with `next` if every entry is valid, ids and names are
    /// unique and the count is within bounds. Otherwise nothing changes.
    pub fn apply(
        &mut self,
        next: Vec<WaylandOutputDescription>,
    ) -> Result<OutputChanges, OutputRegistryError> {
        if next.len() > MAX_WAYLAND_OUTPUTS {
            return Err(OutputRegistryError::TooManyOutputs);
        }
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        for output in &next {
            output.validate().map_err(OutputRegistryError::Invalid)?;
            if !ids.insert(output.id) {
                return Err(OutputRegistryError::DuplicateId);
            }
            if !names.insert(output.name.as_str()) {
                return Err(OutputRegistryError::DuplicateName);
            }
        }
        let mut changes = OutputChanges::default();
        for output in &next {
            match self.outputs.get(&output.id) {
                None => changes.added.push(output.id),
                Some(old) if old != output => changes.updated.push(output.id),
                Some(_) => {}
            }
        }
        changes.removed = self
            .outputs
            .keys()
            .filter(|id| !ids.contains(id))
            .copied()
            .collect();
        self.outputs = next.into_iter().map(|output| (output.id, output)).collect();
        Ok(changes)
    }

    pub fn get(&self, id: WaylandOutputId) -> Option<&WaylandOutputDescription> {
        self.outputs.get(&id)
    }

    pub fn len(&self) -> usize {
        self.outputs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.outputs.is_empty()
    }
}
