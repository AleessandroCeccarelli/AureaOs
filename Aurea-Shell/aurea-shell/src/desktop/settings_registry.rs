// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modular registry for pages and capability groups inside the one System Settings surface.
//!
//! A settings module owns one focused service area. The registry owns only
//! navigation metadata and implementation readiness; it never talks to D-Bus
//! or applies hardware settings.

use super::SettingsCategory;

/// Lifecycle state shown by the Settings page for one registered module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsModuleAvailability {
    /// The page is backed by a working service and its controls are connected.
    Ready,
    /// The page exists, but some service operations or controls are not connected.
    InProgress,
    /// The page is registered as a planned capability, with no active controls.
    #[default]
    Planned,
}

/// Navigation metadata for one independently implementable Settings module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsModuleDescriptor {
    /// Stable, untranslated identifier used by code and persistence.
    pub id: String,
    /// Parent page in the unified Settings sidebar.
    pub category: SettingsCategory,
    /// Localized category title is resolved by Human Interfaces at presentation time.
    pub availability: SettingsModuleAvailability,
}

/// Registry for service modules shown inside the single System Settings window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsModuleRegistry {
    modules: Vec<SettingsModuleDescriptor>,
}

impl Default for SettingsModuleRegistry {
    fn default() -> Self {
        Self::core()
    }
}

impl SettingsModuleRegistry {
    /// Creates the initial navigation registry without claiming unfinished
    /// settings controls are operational.
    pub fn core() -> Self {
        use SettingsCategory as Category;
        use SettingsModuleAvailability as Availability;

        Self {
            modules: vec![
                module("general", Category::General, Availability::InProgress),
                module("appearance", Category::Appearance, Availability::InProgress),
                module(
                    "display-video",
                    Category::DisplayVideo,
                    Availability::InProgress,
                ),
                module("network", Category::Network, Availability::InProgress),
                module("network-wifi", Category::Network, Availability::InProgress),
                module("network-ethernet", Category::Network, Availability::Planned),
                module("network-proxy", Category::Network, Availability::Planned),
                module("network-vpn", Category::Network, Availability::Planned),
                module(
                    "bluetooth-devices",
                    Category::BluetoothDevices,
                    Availability::InProgress,
                ),
                module(
                    "bluetooth-pairing",
                    Category::BluetoothDevices,
                    Availability::InProgress,
                ),
                module(
                    "bluetooth-discovery",
                    Category::BluetoothDevices,
                    Availability::InProgress,
                ),
                module(
                    "bluetooth-service-permissions",
                    Category::PrivacySecurity,
                    Availability::InProgress,
                ),
                module("sound", Category::Sound, Availability::InProgress),
                module("power", Category::Power, Availability::InProgress),
                module("keyboard", Category::Keyboard, Availability::InProgress),
                module("pointing", Category::Pointing, Availability::InProgress),
                module(
                    "pointing-mouse",
                    Category::Pointing,
                    Availability::InProgress,
                ),
                module(
                    "pointing-touchpad",
                    Category::Pointing,
                    Availability::InProgress,
                ),
                module(
                    "pointing-graphics-tablets",
                    Category::Pointing,
                    Availability::Planned,
                ),
                module(
                    "window-management",
                    Category::WindowManagement,
                    Availability::InProgress,
                ),
                module(
                    "privacy-security",
                    Category::PrivacySecurity,
                    Availability::InProgress,
                ),
                module(
                    "privacy-overview",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-app-permissions",
                    Category::PrivacySecurity,
                    Availability::InProgress,
                ),
                module(
                    "privacy-location",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-camera",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-microphone",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-screen-audio",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-network-access",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-files-folders",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-clipboard",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-notifications",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-ai-context",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "privacy-diagnostics-sharing",
                    Category::PrivacySecurity,
                    Availability::Planned,
                ),
                module(
                    "accessibility",
                    Category::Accessibility,
                    Availability::InProgress,
                ),
                module("about", Category::About, Availability::InProgress),
            ],
        }
    }

    /// Returns every registered module in stable sidebar order.
    pub fn modules(&self) -> &[SettingsModuleDescriptor] {
        &self.modules
    }

    /// Returns modules belonging to one category page.
    pub fn modules_for(
        &self,
        category: SettingsCategory,
    ) -> impl Iterator<Item = &SettingsModuleDescriptor> {
        self.modules
            .iter()
            .filter(move |module| module.category == category)
    }

    /// Registers or replaces one module by its stable identifier.
    ///
    /// Replacing an existing id preserves its position in the sidebar. New
    /// modules are appended, so feature crates can be integrated incrementally.
    pub fn register(&mut self, descriptor: SettingsModuleDescriptor) {
        if let Some(existing) = self
            .modules
            .iter_mut()
            .find(|module| module.id == descriptor.id)
        {
            *existing = descriptor;
        } else {
            self.modules.push(descriptor);
        }
    }

    /// Updates readiness without changing module identity or navigation order.
    pub fn set_availability(&mut self, id: &str, availability: SettingsModuleAvailability) -> bool {
        let Some(module) = self.modules.iter_mut().find(|module| module.id == id) else {
            return false;
        };
        module.availability = availability;
        true
    }
}

fn module(
    id: &str,
    category: SettingsCategory,
    availability: SettingsModuleAvailability,
) -> SettingsModuleDescriptor {
    SettingsModuleDescriptor {
        id: id.to_owned(),
        category,
        availability,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_registry_keeps_service_pages_inside_one_settings_navigation() {
        let registry = SettingsModuleRegistry::default();
        assert!(registry.modules_for(SettingsCategory::Network).count() >= 4);
        assert!(
            registry
                .modules_for(SettingsCategory::BluetoothDevices)
                .count()
                >= 3
        );
        assert_eq!(registry.modules_for(SettingsCategory::Sound).count(), 1);
        assert!(
            registry
                .modules_for(SettingsCategory::PrivacySecurity)
                .count()
                >= 10
        );
        assert!(
            registry
                .modules()
                .iter()
                .any(|module| module.id == "bluetooth-service-permissions"
                    && module.category == SettingsCategory::PrivacySecurity)
        );
    }

    #[test]
    fn registering_a_service_module_is_idempotent_by_stable_id() {
        let mut registry = SettingsModuleRegistry::default();
        registry.register(module(
            "network",
            SettingsCategory::Network,
            SettingsModuleAvailability::Ready,
        ));
        assert_eq!(
            registry
                .modules()
                .iter()
                .filter(|module| module.id == "network")
                .count(),
            1
        );
        assert_eq!(
            registry
                .modules_for(SettingsCategory::Network)
                .next()
                .unwrap()
                .availability,
            SettingsModuleAvailability::Ready
        );
    }

    #[test]
    fn readiness_updates_do_not_create_unknown_modules() {
        let mut registry = SettingsModuleRegistry::default();
        assert!(!registry.set_availability("unknown-service", SettingsModuleAvailability::Ready));
        assert!(registry.set_availability("network", SettingsModuleAvailability::Ready));
    }
}
