// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/settings_registry.rs.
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


#[test]
fn shield_protection_is_registered_as_in_progress_not_fully_ready() {
    let registry = SettingsModuleRegistry::default();
    let shield = registry
        .modules()
        .iter()
        .find(|module| module.id == "privacy-shield-protection")
        .expect("Shield protection module must be registered");

    assert_eq!(shield.category, SettingsCategory::PrivacySecurity);
    assert_eq!(shield.availability, SettingsModuleAvailability::InProgress);
}
