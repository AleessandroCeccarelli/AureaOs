// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Color Management

//! In-memory registry for validated color profile configurations.

use std::collections::BTreeMap;

use crate::{ColorConfigurationError, ColorConfigurationId, ColorProfileConfiguration};

/// Coordinates creation, replacement and removal of named color configurations.
///
/// Persistence and display assignment are intentionally handled by higher-level
/// services. The registry never modifies the referenced ICC profile bytes.
#[derive(Debug, Default)]
pub struct ColorConfigurationManager {
    configurations: BTreeMap<ColorConfigurationId, ColorProfileConfiguration>,
}

impl ColorConfigurationManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a new configuration; existing identifiers are never overwritten.
    pub fn create(
        &mut self,
        configuration: ColorProfileConfiguration,
    ) -> Result<(), ColorConfigurationError> {
        if self.configurations.contains_key(configuration.id()) {
            return Err(ColorConfigurationError::DuplicateId);
        }
        self.configurations
            .insert(configuration.id().clone(), configuration);
        Ok(())
    }

    /// Replaces a configuration while preserving its stable identifier.
    pub fn update(
        &mut self,
        id: &ColorConfigurationId,
        configuration: ColorProfileConfiguration,
    ) -> Result<(), ColorConfigurationError> {
        if !self.configurations.contains_key(id) {
            return Err(ColorConfigurationError::ConfigurationNotFound);
        }
        if configuration.id() != id {
            return Err(ColorConfigurationError::IdMismatch);
        }
        self.configurations.insert(id.clone(), configuration);
        Ok(())
    }

    pub fn get(&self, id: &ColorConfigurationId) -> Option<&ColorProfileConfiguration> {
        self.configurations.get(id)
    }

    /// Returns configurations in stable identifier order.
    pub fn list(&self) -> Vec<&ColorProfileConfiguration> {
        self.configurations.values().collect()
    }

    pub fn remove(
        &mut self,
        id: &ColorConfigurationId,
    ) -> Result<ColorProfileConfiguration, ColorConfigurationError> {
        self.configurations
            .remove(id)
            .ok_or(ColorConfigurationError::ConfigurationNotFound)
    }
}

