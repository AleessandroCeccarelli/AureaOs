// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-desktop-api
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn binding(keysym: u32) -> KeyboardShortcutBinding {
    KeyboardShortcutBinding::new(
        keysym,
        KeyboardShortcutModifiers {
            super_key: true,
            ..Default::default()
        },
    )
    .unwrap()
}

fn descriptor(id: &str, key: u32) -> KeyboardShortcutDescriptor {
    KeyboardShortcutDescriptor {
        id: KeyboardShortcutId::new(id).unwrap(),
        category: KeyboardShortcutCategory::System,
        label: id.to_owned(),
        description: None,
        default_binding: binding(key),
        current_binding: Some(binding(key)),
        can_disable: true,
        user_configurable: true,
    }
}

#[test]
fn rejects_duplicate_bindings_without_mutating_the_existing_assignment() {
    let controller = KeyboardShortcutSettingsController::in_memory();
    controller.publish_catalogue(vec![
        descriptor("system.settings", 0x69),
        descriptor("system.run", 0x72),
    ]);
    let result = controller.set_binding(
        &KeyboardShortcutId::new("system.run").unwrap(),
        binding(0x69),
    );
    assert_eq!(result, Err(KeyboardShortcutEditError::BindingConflict));
    assert_eq!(
        controller.snapshot().shortcuts[1].current_binding,
        Some(binding(0x72))
    );
}

#[test]
fn supports_disable_and_reset_of_configurable_shortcuts() {
    let controller = KeyboardShortcutSettingsController::in_memory();
    controller.publish_catalogue(vec![descriptor("system.settings", 0x69)]);
    let id = KeyboardShortcutId::new("system.settings").unwrap();
    assert!(controller.disable(&id).is_ok());
    assert_eq!(controller.snapshot().shortcuts[0].current_binding, None);
    assert!(controller.reset(&id).is_ok());
    assert_eq!(
        controller.snapshot().shortcuts[0].current_binding,
        Some(binding(0x69))
    );
}

#[test]
fn preserves_user_binding_when_catalogue_is_refreshed() {
    let controller = KeyboardShortcutSettingsController::in_memory();
    controller.publish_catalogue(vec![descriptor("system.settings", 0x69)]);
    let id = KeyboardShortcutId::new("system.settings").unwrap();
    controller.set_binding(&id, binding(0x6a)).unwrap();
    controller.publish_catalogue(vec![descriptor("system.settings", 0x69)]);
    assert_eq!(
        controller.snapshot().shortcuts[0].current_binding,
        Some(binding(0x6a))
    );
}
#[test]
fn default_catalogue_has_unique_bindings_and_only_global_shortcuts() {
    let catalogue = default_keyboard_shortcut_catalogue();
    let mut bindings = std::collections::HashSet::new();
    assert!(!catalogue.is_empty());
    for shortcut in &catalogue {
        assert!(
            bindings.insert(shortcut.default_binding),
            "duplicate default binding: {}",
            shortcut.id.as_str()
        );
        assert!(shortcut.user_configurable);
        assert!(shortcut.current_binding == Some(shortcut.default_binding));
    }
    assert!(
        catalogue
            .iter()
            .any(|item| item.id.as_str() == "windows.run")
    );
    assert!(
        catalogue
            .iter()
            .any(|item| item.id.as_str() == "workspaces.create")
    );
    assert!(
        catalogue
            .iter()
            .any(|item| item.id.as_str() == "workspaces.close")
    );
    assert!(
        catalogue
            .iter()
            .any(|item| item.id.as_str() == "workspaces.move-window-next")
    );
    assert!(
        !catalogue
            .iter()
            .any(|item| item.id.as_str() == "application.copy")
    );
}

#[test]
fn shortcut_store_round_trips_custom_and_disabled_bindings() {
    let path = std::env::temp_dir().join(format!(
        "aurea-shortcuts-store-{}-{}.conf",
        std::process::id(),
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed),
    ));
    let custom_id = KeyboardShortcutId::new("windows.quick-settings").unwrap();
    let disabled_id = KeyboardShortcutId::new("windows.task-view").unwrap();
    let mut entries = HashMap::new();
    entries.insert(custom_id.clone(), Some(binding(0x71)));
    entries.insert(disabled_id.clone(), None);

    persist_store(&path, &entries).unwrap();
    let restored = load_store(&path).unwrap();
    let _ = fs::remove_file(&path);

    assert_eq!(restored.get(&custom_id), Some(&Some(binding(0x71))));
    assert_eq!(restored.get(&disabled_id), Some(&None));
}

#[test]
fn shortcut_store_rejects_unknown_versions_and_malformed_records() {
    let path = std::env::temp_dir().join(format!(
        "aurea-shortcuts-invalid-{}-{}.conf",
        std::process::id(),
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed),
    ));
    fs::write(&path, "AUREAOS-KEYBOARD-SHORTCUTS\t99\n").unwrap();
    let result = load_store(&path);
    let _ = fs::remove_file(&path);
    assert!(result.is_err());
}
