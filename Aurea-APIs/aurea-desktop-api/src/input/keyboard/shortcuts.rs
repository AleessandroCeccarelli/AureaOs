// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! User-configurable global desktop keyboard shortcut contracts.
//!
//! The API stores semantic shortcut identities and physical keysyms; it does
//! not know compositor actions or intercept application-owned key sequences.

use std::sync::{Arc, Mutex, PoisonError};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyboardShortcutId(String);

impl KeyboardShortcutId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        if value.is_empty() || value.len() > 128
            || !value.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
        { return None; }
        Some(Self(value))
    }
    pub fn as_str(&self) -> &str { &self.0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct KeyboardShortcutModifiers {
    pub super_key: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyboardShortcutBinding {
    pub keysym: u32,
    pub modifiers: KeyboardShortcutModifiers,
}

impl KeyboardShortcutBinding {
    pub fn new(keysym: u32, modifiers: KeyboardShortcutModifiers) -> Option<Self> {
        (keysym != 0).then_some(Self { keysym, modifiers })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardShortcutCategory {
    System,
    Windows,
    Workspaces,
    Accessibility,
    Input,
    Media,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardShortcutDescriptor {
    pub id: KeyboardShortcutId,
    pub category: KeyboardShortcutCategory,
    pub label: String,
    pub description: Option<String>,
    pub default_binding: KeyboardShortcutBinding,
    pub current_binding: Option<KeyboardShortcutBinding>,
    pub can_disable: bool,
    pub user_configurable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyboardShortcutSettingsSnapshot {
    pub shortcuts: Vec<KeyboardShortcutDescriptor>,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardShortcutEditError {
    UnknownShortcut,
    NotConfigurable,
    CannotDisable,
    BindingConflict,
}

#[derive(Debug, Clone, Default)]
pub struct KeyboardShortcutSettingsController {
    state: Arc<Mutex<KeyboardShortcutSettingsSnapshot>>,
}

impl KeyboardShortcutSettingsController {
    fn lock(&self) -> std::sync::MutexGuard<'_, KeyboardShortcutSettingsSnapshot> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces the system catalogue and preserves still-valid user choices.
    pub fn publish_catalogue(&self, descriptors: Vec<KeyboardShortcutDescriptor>) {
        let mut state = self.lock();
        let previous: std::collections::HashMap<_, _> = state.shortcuts.iter()
            .map(|item| (item.id.clone(), item.current_binding)).collect();
        let mut next = Vec::with_capacity(descriptors.len());
        for mut descriptor in descriptors {
            if descriptor.user_configurable {
                if let Some(binding) = previous.get(&descriptor.id) {
                    descriptor.current_binding = *binding;
                }
            } else {
                descriptor.current_binding = Some(descriptor.default_binding);
            }
            next.push(descriptor);
        }
        let mut occupied = std::collections::HashSet::new();
        for descriptor in &mut next {
            if let Some(binding) = descriptor.current_binding && !occupied.insert(binding) {
                descriptor.current_binding = Some(descriptor.default_binding);
                occupied.insert(descriptor.default_binding);
            }
        }
        state.shortcuts = next;
        state.revision = state.revision.wrapping_add(1);
    }

    pub fn snapshot(&self) -> KeyboardShortcutSettingsSnapshot { self.lock().clone() }

    pub fn set_binding(&self, id: &KeyboardShortcutId, binding: KeyboardShortcutBinding)
        -> Result<u64, KeyboardShortcutEditError>
    {
        let mut state = self.lock();
        let index = state.shortcuts.iter().position(|item| &item.id == id)
            .ok_or(KeyboardShortcutEditError::UnknownShortcut)?;
        if !state.shortcuts[index].user_configurable {
            return Err(KeyboardShortcutEditError::NotConfigurable);
        }
        if state.shortcuts.iter().enumerate().any(|(other, item)|
            other != index && item.current_binding == Some(binding))
        { return Err(KeyboardShortcutEditError::BindingConflict); }
        state.shortcuts[index].current_binding = Some(binding);
        state.revision = state.revision.wrapping_add(1);
        Ok(state.revision)
    }

    pub fn disable(&self, id: &KeyboardShortcutId) -> Result<u64, KeyboardShortcutEditError> {
        let mut state = self.lock();
        let item = state.shortcuts.iter_mut().find(|item| &item.id == id)
            .ok_or(KeyboardShortcutEditError::UnknownShortcut)?;
        if !item.user_configurable { return Err(KeyboardShortcutEditError::NotConfigurable); }
        if !item.can_disable { return Err(KeyboardShortcutEditError::CannotDisable); }
        item.current_binding = None;
        state.revision = state.revision.wrapping_add(1);
        Ok(state.revision)
    }

    pub fn reset(&self, id: &KeyboardShortcutId) -> Result<u64, KeyboardShortcutEditError> {
        let mut state = self.lock();
        let index = state.shortcuts.iter().position(|item| &item.id == id)
            .ok_or(KeyboardShortcutEditError::UnknownShortcut)?;
        if !state.shortcuts[index].user_configurable {
            return Err(KeyboardShortcutEditError::NotConfigurable);
        }
        let binding = state.shortcuts[index].default_binding;
        if state.shortcuts.iter().enumerate().any(|(other, item)|
            other != index && item.current_binding == Some(binding))
        { return Err(KeyboardShortcutEditError::BindingConflict); }
        state.shortcuts[index].current_binding = Some(binding);
        state.revision = state.revision.wrapping_add(1);
        Ok(state.revision)
    }

    pub fn reset_all(&self) -> Result<u64, KeyboardShortcutEditError> {
        let mut state = self.lock();
        let mut occupied = std::collections::HashSet::new();
        for item in &state.shortcuts {
            if !item.user_configurable && let Some(binding) = item.current_binding {
                occupied.insert(binding);
            }
        }
        for item in &state.shortcuts {
            if item.user_configurable && !occupied.insert(item.default_binding) {
                return Err(KeyboardShortcutEditError::BindingConflict);
            }
        }
        for item in &mut state.shortcuts {
            if item.user_configurable { item.current_binding = Some(item.default_binding); }
        }
        state.revision = state.revision.wrapping_add(1);
        Ok(state.revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding(keysym: u32) -> KeyboardShortcutBinding {
        KeyboardShortcutBinding::new(keysym, KeyboardShortcutModifiers { super_key: true, ..Default::default() }).unwrap()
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
        let controller = KeyboardShortcutSettingsController::default();
        controller.publish_catalogue(vec![descriptor("system.settings", 0x69), descriptor("system.run", 0x72)]);
        let result = controller.set_binding(&KeyboardShortcutId::new("system.run").unwrap(), binding(0x69));
        assert_eq!(result, Err(KeyboardShortcutEditError::BindingConflict));
        assert_eq!(controller.snapshot().shortcuts[1].current_binding, Some(binding(0x72)));
    }

    #[test]
    fn supports_disable_and_reset_of_configurable_shortcuts() {
        let controller = KeyboardShortcutSettingsController::default();
        controller.publish_catalogue(vec![descriptor("system.settings", 0x69)]);
        let id = KeyboardShortcutId::new("system.settings").unwrap();
        assert!(controller.disable(&id).is_ok());
        assert_eq!(controller.snapshot().shortcuts[0].current_binding, None);
        assert!(controller.reset(&id).is_ok());
        assert_eq!(controller.snapshot().shortcuts[0].current_binding, Some(binding(0x69)));
    }

    #[test]
    fn preserves_user_binding_when_catalogue_is_refreshed() {
        let controller = KeyboardShortcutSettingsController::default();
        controller.publish_catalogue(vec![descriptor("system.settings", 0x69)]);
        let id = KeyboardShortcutId::new("system.settings").unwrap();
        controller.set_binding(&id, binding(0x6a)).unwrap();
        controller.publish_catalogue(vec![descriptor("system.settings", 0x69)]);
        assert_eq!(controller.snapshot().shortcuts[0].current_binding, Some(binding(0x6a)));
    }
}
