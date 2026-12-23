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
