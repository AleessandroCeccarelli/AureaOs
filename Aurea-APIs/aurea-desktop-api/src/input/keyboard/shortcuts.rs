// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! User-configurable global desktop keyboard shortcut contracts.
//!
//! The API stores semantic shortcut identities and physical keysyms; it does
//! not know compositor actions or intercept application-owned key sequences.

use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);
const STORE_HEADER: &str = "AUREAOS-KEYBOARD-SHORTCUTS\t1";

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyboardShortcutId(String);

impl KeyboardShortcutId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 128
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
        {
            return None;
        }
        Some(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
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
    PersistenceFailed,
}

#[derive(Debug, Clone)]
pub struct KeyboardShortcutSettingsController {
    state: Arc<Mutex<KeyboardShortcutSettingsSnapshot>>,
    store: Arc<ShortcutSettingsStore>,
}

impl Default for KeyboardShortcutSettingsController {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(KeyboardShortcutSettingsSnapshot::default())),
            store: Arc::new(ShortcutSettingsStore::default()),
        }
    }
}

#[derive(Debug)]
struct ShortcutSettingsStore {
    path: Option<PathBuf>,
    persisted: Mutex<HashMap<KeyboardShortcutId, Option<KeyboardShortcutBinding>>>,
    writable: bool,
}

impl Default for ShortcutSettingsStore {
    fn default() -> Self {
        #[cfg(test)]
        {
            return Self::in_memory();
        }
        #[cfg(not(test))]
        {
            let Some(path) = default_store_path() else {
                return Self {
                    path: None,
                    persisted: Mutex::new(HashMap::new()),
                    writable: false,
                };
            };
            match load_store(&path) {
                Ok(persisted) => Self {
                    path: Some(path),
                    persisted: Mutex::new(persisted),
                    writable: true,
                },
                Err(_) => Self {
                    path: Some(path),
                    persisted: Mutex::new(HashMap::new()),
                    writable: false,
                },
            }
        }
    }
}

impl ShortcutSettingsStore {
    fn in_memory() -> Self {
        Self {
            path: None,
            persisted: Mutex::new(HashMap::new()),
            writable: true,
        }
    }
}

impl ShortcutSettingsStore {
    fn load_bindings(&self) -> HashMap<KeyboardShortcutId, Option<KeyboardShortcutBinding>> {
        self.persisted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn save(
        &self,
        snapshot: &KeyboardShortcutSettingsSnapshot,
    ) -> Result<(), KeyboardShortcutEditError> {
        if self.path.is_none() && self.writable {
            let mut persisted = self
                .persisted
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            persisted.clear();
            for shortcut in &snapshot.shortcuts {
                if shortcut.user_configurable {
                    persisted.insert(shortcut.id.clone(), shortcut.current_binding);
                }
            }
            return Ok(());
        }
        #[cfg(test)]
        {
            let _ = snapshot;
            let _ = (&self.path, self.writable);
            return Ok(());
        }
        #[cfg(not(test))]
        {
            if !self.writable {
                return Err(KeyboardShortcutEditError::PersistenceFailed);
            }
            let path = self
                .path
                .as_deref()
                .ok_or(KeyboardShortcutEditError::PersistenceFailed)?;
            let mut persisted = self
                .persisted
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let mut next = persisted.clone();
            for shortcut in &snapshot.shortcuts {
                if !shortcut.user_configurable {
                    continue;
                }
                if shortcut.current_binding == Some(shortcut.default_binding) {
                    // Keep the catalogue's future defaults authoritative unless the
                    // user has actually overridden or disabled this shortcut.
                    next.remove(&shortcut.id);
                } else {
                    next.insert(shortcut.id.clone(), shortcut.current_binding);
                }
            }
            persist_store(path, &next).map_err(|_| KeyboardShortcutEditError::PersistenceFailed)?;
            *persisted = next;
            Ok(())
        }
    }
}

fn default_store_path() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(home).join("aureaos/keyboard-shortcuts.conf"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config/aureaos/keyboard-shortcuts.conf"))
}

fn load_store(
    path: &Path,
) -> io::Result<HashMap<KeyboardShortcutId, Option<KeyboardShortcutBinding>>> {
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error),
    };
    let mut lines = content.lines();
    if lines.next() != Some(STORE_HEADER) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported keyboard shortcut settings format",
        ));
    }
    let mut result = HashMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split('\t');
        let id = fields
            .next()
            .and_then(KeyboardShortcutId::new)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid shortcut identifier")
            })?;
        let key = fields
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing shortcut key"))?;
        let modifiers = fields
            .next()
            .and_then(|value| u8::from_str_radix(value, 16).ok())
            .filter(|value| value & !0x0f == 0)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid shortcut modifiers")
            })?;
        if fields.next().is_some() || result.contains_key(&id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "duplicate or malformed shortcut entry",
            ));
        }
        let binding = if key == "-" {
            None
        } else {
            let keysym = u32::from_str_radix(key, 16)
                .ok()
                .filter(|value| *value != 0)
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "invalid shortcut keysym")
                })?;
            Some(KeyboardShortcutBinding {
                keysym,
                modifiers: KeyboardShortcutModifiers {
                    super_key: modifiers & 1 != 0,
                    ctrl: modifiers & 2 != 0,
                    alt: modifiers & 4 != 0,
                    shift: modifiers & 8 != 0,
                },
            })
        };
        result.insert(id, binding);
    }
    Ok(result)
}

fn persist_store(
    path: &Path,
    entries: &HashMap<KeyboardShortcutId, Option<KeyboardShortcutBinding>>,
) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "shortcut settings path has no parent",
        )
    })?;
    fs::create_dir_all(parent)?;
    let mut rows: Vec<_> = entries.iter().collect();
    rows.sort_by(|left, right| left.0.cmp(right.0));
    let mut content = String::from(STORE_HEADER);
    content.push('\n');
    for (id, binding) in rows {
        let (key, flags) = match binding {
            Some(binding) => {
                let modifiers = binding.modifiers;
                let flags = u8::from(modifiers.super_key)
                    | (u8::from(modifiers.ctrl) << 1)
                    | (u8::from(modifiers.alt) << 2)
                    | (u8::from(modifiers.shift) << 3);
                (format!("{:08x}", binding.keysym), flags)
            }
            None => ("-".to_owned(), 0),
        };
        content.push_str(&format!("{}\t{}\t{:02x}\n", id.as_str(), key, flags));
    }
    let temporary = path.with_extension(format!(
        "conf.{}.{}.tmp",
        std::process::id(),
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let write_result = (|| {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        Ok::<(), io::Error>(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    write_result
}

impl KeyboardShortcutSettingsController {
    /// Creates an isolated controller that never reads or writes user settings.
    ///
    /// Intended for deterministic tests and temporary in-memory shortcut sessions.
    pub fn in_memory() -> Self {
        Self {
            state: Arc::new(Mutex::new(KeyboardShortcutSettingsSnapshot::default())),
            store: Arc::new(ShortcutSettingsStore::in_memory()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, KeyboardShortcutSettingsSnapshot> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces the system catalogue and preserves still-valid user choices.
    pub fn publish_catalogue(&self, descriptors: Vec<KeyboardShortcutDescriptor>) {
        let mut state = self.lock();
        let previous: HashMap<_, _> = state
            .shortcuts
            .iter()
            .map(|item| (item.id.clone(), item.current_binding))
            .collect();
        let persisted = self.store.load_bindings();
        let mut next = Vec::with_capacity(descriptors.len());
        for mut descriptor in descriptors {
            if descriptor.user_configurable {
                if let Some(binding) = persisted.get(&descriptor.id) {
                    descriptor.current_binding = *binding;
                } else if let Some(binding) = previous.get(&descriptor.id) {
                    descriptor.current_binding = *binding;
                }
            } else {
                descriptor.current_binding = Some(descriptor.default_binding);
            }
            next.push(descriptor);
        }
        let mut occupied = std::collections::HashSet::new();
        for descriptor in &mut next {
            if let Some(binding) = descriptor.current_binding
                && !occupied.insert(binding)
            {
                descriptor.current_binding = Some(descriptor.default_binding);
                occupied.insert(descriptor.default_binding);
            }
        }
        state.shortcuts = next;
        state.revision = state.revision.wrapping_add(1);
    }

    pub fn snapshot(&self) -> KeyboardShortcutSettingsSnapshot {
        self.lock().clone()
    }

    pub fn set_binding(
        &self,
        id: &KeyboardShortcutId,
        binding: KeyboardShortcutBinding,
    ) -> Result<u64, KeyboardShortcutEditError> {
        let mut state = self.lock();
        let index = state
            .shortcuts
            .iter()
            .position(|item| &item.id == id)
            .ok_or(KeyboardShortcutEditError::UnknownShortcut)?;
        if !state.shortcuts[index].user_configurable {
            return Err(KeyboardShortcutEditError::NotConfigurable);
        }
        if state
            .shortcuts
            .iter()
            .enumerate()
            .any(|(other, item)| other != index && item.current_binding == Some(binding))
        {
            return Err(KeyboardShortcutEditError::BindingConflict);
        }
        let mut next = state.clone();
        next.shortcuts[index].current_binding = Some(binding);
        next.revision = next.revision.wrapping_add(1);
        self.store.save(&next)?;
        *state = next;
        Ok(state.revision)
    }

    pub fn disable(&self, id: &KeyboardShortcutId) -> Result<u64, KeyboardShortcutEditError> {
        let mut state = self.lock();
        let index = state
            .shortcuts
            .iter()
            .position(|item| &item.id == id)
            .ok_or(KeyboardShortcutEditError::UnknownShortcut)?;
        if !state.shortcuts[index].user_configurable {
            return Err(KeyboardShortcutEditError::NotConfigurable);
        }
        if !state.shortcuts[index].can_disable {
            return Err(KeyboardShortcutEditError::CannotDisable);
        }
        let mut next = state.clone();
        next.shortcuts[index].current_binding = None;
        next.revision = next.revision.wrapping_add(1);
        self.store.save(&next)?;
        *state = next;
        Ok(state.revision)
    }

    pub fn reset(&self, id: &KeyboardShortcutId) -> Result<u64, KeyboardShortcutEditError> {
        let mut state = self.lock();
        let index = state
            .shortcuts
            .iter()
            .position(|item| &item.id == id)
            .ok_or(KeyboardShortcutEditError::UnknownShortcut)?;
        if !state.shortcuts[index].user_configurable {
            return Err(KeyboardShortcutEditError::NotConfigurable);
        }
        let binding = state.shortcuts[index].default_binding;
        if state
            .shortcuts
            .iter()
            .enumerate()
            .any(|(other, item)| other != index && item.current_binding == Some(binding))
        {
            return Err(KeyboardShortcutEditError::BindingConflict);
        }
        let mut next = state.clone();
        next.shortcuts[index].current_binding = Some(binding);
        next.revision = next.revision.wrapping_add(1);
        self.store.save(&next)?;
        *state = next;
        Ok(state.revision)
    }

    pub fn reset_all(&self) -> Result<u64, KeyboardShortcutEditError> {
        let mut state = self.lock();
        let mut occupied = std::collections::HashSet::new();
        for item in &state.shortcuts {
            if !item.user_configurable
                && let Some(binding) = item.current_binding
            {
                occupied.insert(binding);
            }
        }
        for item in &state.shortcuts {
            if item.user_configurable && !occupied.insert(item.default_binding) {
                return Err(KeyboardShortcutEditError::BindingConflict);
            }
        }
        let mut next = state.clone();
        for item in &mut next.shortcuts {
            if item.user_configurable {
                item.current_binding = Some(item.default_binding);
            }
        }
        next.revision = next.revision.wrapping_add(1);
        self.store.save(&next)?;
        *state = next;
        Ok(state.revision)
    }
}

/// Returns the authoritative catalogue of currently implemented global shortcuts.
///
/// Modifier-only keys and application-owned chords are deliberately excluded:
/// the former need a dedicated capture model, while the latter belong to clients.
pub fn default_keyboard_shortcut_catalogue() -> Vec<KeyboardShortcutDescriptor> {
    use KeyboardShortcutCategory as Category;
    use KeyboardShortcutModifiers as Mods;

    fn item(
        id: &str,
        category: KeyboardShortcutCategory,
        label: &str,
        keysym: u32,
        modifiers: KeyboardShortcutModifiers,
    ) -> KeyboardShortcutDescriptor {
        let binding = KeyboardShortcutBinding { keysym, modifiers };
        KeyboardShortcutDescriptor {
            id: KeyboardShortcutId::new(id).expect("static shortcut id is valid"),
            category,
            label: label.to_owned(),
            description: None,
            default_binding: binding,
            current_binding: Some(binding),
            can_disable: true,
            user_configurable: true,
        }
    }

    let win = Mods {
        super_key: true,
        ..Mods::default()
    };
    let win_shift = Mods {
        super_key: true,
        shift: true,
        ..Mods::default()
    };
    let win_ctrl = Mods {
        super_key: true,
        ctrl: true,
        ..Mods::default()
    };
    let win_ctrl_shift = Mods {
        super_key: true,
        ctrl: true,
        shift: true,
        ..Mods::default()
    };
    let win_alt = Mods {
        super_key: true,
        alt: true,
        ..Mods::default()
    };

    vec![
        item(
            "windows.task-view",
            Category::Windows,
            "Task View",
            0xff09,
            win,
        ),
        item(
            "windows.snap-layouts",
            Category::Windows,
            "Snap Layouts",
            0x7a,
            win,
        ),
        item(
            "windows.quick-settings",
            Category::System,
            "Quick Settings",
            0x61,
            win,
        ),
        item(
            "windows.clipboard-history",
            Category::System,
            "Clipboard history",
            0x76,
            win,
        ),
        item(
            "windows.notifications",
            Category::System,
            "Notification center",
            0x6e,
            win,
        ),
        item(
            "windows.settings",
            Category::System,
            "System Settings",
            0x69,
            win,
        ),
        item(
            "windows.accessibility",
            Category::Accessibility,
            "Accessibility settings",
            0x75,
            win,
        ),
        item(
            "windows.display",
            Category::System,
            "Display settings",
            0x70,
            win,
        ),
        item(
            "windows.sound",
            Category::System,
            "Sound settings",
            0x76,
            win_ctrl,
        ),
        item(
            "windows.file-manager",
            Category::Windows,
            "Open Fides",
            0x65,
            win,
        ),
        item("windows.run", Category::System, "Run", 0x72, win),
        item(
            "windows.show-desktop",
            Category::Windows,
            "Show desktop",
            0x64,
            win,
        ),
        item(
            "windows.minimize-all",
            Category::Windows,
            "Minimize all windows",
            0x6d,
            win,
        ),
        item(
            "windows.restore-all",
            Category::Windows,
            "Restore minimized windows",
            0x6d,
            win_shift,
        ),
        item(
            "windows.minimize-others",
            Category::Windows,
            "Minimize other windows",
            0xff50,
            win,
        ),
        item(
            "windows.snap-left",
            Category::Windows,
            "Snap window left",
            0xff51,
            win,
        ),
        item(
            "windows.snap-right",
            Category::Windows,
            "Snap window right",
            0xff53,
            win,
        ),
        item(
            "windows.maximize",
            Category::Windows,
            "Maximize window",
            0xff52,
            win,
        ),
        item(
            "windows.minimize-restore",
            Category::Windows,
            "Minimize or restore window",
            0xff54,
            win,
        ),
        item(
            "windows.move-monitor-left",
            Category::Windows,
            "Move window to previous monitor",
            0xff51,
            win_shift,
        ),
        item(
            "windows.move-monitor-right",
            Category::Windows,
            "Move window to next monitor",
            0xff53,
            win_shift,
        ),
        item(
            "windows.maximize-vertical",
            Category::Windows,
            "Maximize window vertically",
            0xff52,
            win_shift,
        ),
        item(
            "windows.restore-vertical",
            Category::Windows,
            "Restore vertical window size",
            0xff54,
            win_shift,
        ),
        item(
            "windows.snap-top",
            Category::Windows,
            "Snap window to top",
            0xff52,
            win_alt,
        ),
        item(
            "windows.snap-bottom",
            Category::Windows,
            "Snap window to bottom",
            0xff54,
            win_alt,
        ),
        item(
            "workspaces.create",
            Category::Workspaces,
            "Create workspace",
            0x64,
            win_ctrl,
        ),
        item(
            "workspaces.close",
            Category::Workspaces,
            "Close current workspace",
            0xffc1,
            win_ctrl,
        ),
        item(
            "workspaces.previous",
            Category::Workspaces,
            "Previous workspace",
            0xff51,
            win_ctrl,
        ),
        item(
            "workspaces.next",
            Category::Workspaces,
            "Next workspace",
            0xff53,
            win_ctrl,
        ),
        item(
            "workspaces.move-window-previous",
            Category::Workspaces,
            "Move window to previous workspace",
            0xff51,
            win_ctrl_shift,
        ),
        item(
            "workspaces.move-window-next",
            Category::Workspaces,
            "Move window to next workspace",
            0xff53,
            win_ctrl_shift,
        ),
        item(
            "windows.emoji-picker",
            Category::Input,
            "Emoji picker",
            0x2e,
            win,
        ),
    ]
}

#[cfg(test)]
mod tests {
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
        let controller = KeyboardShortcutSettingsController::default();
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
        let controller = KeyboardShortcutSettingsController::default();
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
        let controller = KeyboardShortcutSettingsController::default();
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
}
