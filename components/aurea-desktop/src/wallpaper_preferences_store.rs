// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Atomic persistence for the user's still-image wallpaper preferences.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};

use aurea_desktop_api::desktop::{WallpaperPreferences, WallpaperScaleMode};

/// Stores wallpaper selection and fit mode in the per-user AureaOS config.
pub struct WallpaperPreferencesStore {
    path: PathBuf,
}

impl WallpaperPreferencesStore {
    pub fn new() -> io::Result<Self> {
        let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(path) if !path.is_empty() => PathBuf::from(path),
            _ => {
                let home = std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotFound,
                            "neither XDG_CONFIG_HOME nor HOME is set",
                        )
                    })?;
                PathBuf::from(home).join(".config")
            }
        };
        Ok(Self {
            path: config_home.join("aureaos").join("wallpaper.conf"),
        })
    }

    /// Loads preferences; a missing file means default wallpaper and Fill mode.
    pub fn load(&self) -> io::Result<WallpaperPreferences> {
        let content = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(WallpaperPreferences::default());
            }
            Err(error) => return Err(error),
        };
        parse_preferences(&content).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid wallpaper configuration",
            )
        })
    }

    /// Loads a separate preference set for each virtual workspace.
    ///
    /// Existing single-wallpaper files are migrated in memory by applying the
    /// same preference to the four initial workspaces.
    pub fn load_workspaces(&self) -> io::Result<Vec<WallpaperPreferences>> {
        let content = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(vec![WallpaperPreferences::default(); 4]);
            }
            Err(error) => return Err(error),
        };
        parse_workspace_preferences(&content).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid workspace wallpaper configuration",
            )
        })
    }

    /// Persists one preference set per virtual workspace.
    pub fn save_workspaces(&self, preferences: &[WallpaperPreferences]) -> io::Result<()> {
        if preferences.is_empty() || preferences.len() > 16 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "workspace wallpaper count must be between 1 and 16",
            ));
        }
        let mut content = String::new();
        for (index, preference) in preferences.iter().enumerate() {
            let path = preference.image_path().unwrap_or("");
            let escaped_path = encode_path(path);
            let mode = encode_mode(preference.scale_mode());
            content.push_str(&format!("workspace.{index}.path={escaped_path}\n"));
            content.push_str(&format!("workspace.{index}.mode={mode}\n"));
        }
        self.write_atomic(&content)
    }

    fn write_atomic(&self, content: &str) -> io::Result<()> {
        self.write_atomic_at(&self.path, content)
    }

    fn write_atomic_at(&self, path: &std::path::Path, content: &str) -> io::Result<()> {
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "wallpaper config path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let temporary = path.with_extension(format!("conf.{}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        let result = file
            .write_all(content.as_bytes())
            .and_then(|()| file.sync_all());
        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        drop(file);
        if let Err(error) = fs::rename(&temporary, path) {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        Ok(())
    }

    /// Loads the stable workspace ordering and active workspace identity.
    pub fn load_workspace_registry(&self) -> io::Result<Option<(Vec<u64>, u64, u64)>> {
        let path = self.path.with_file_name("workspaces.conf");
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        parse_workspace_registry(&content).map(Some).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid workspace registry configuration",
            )
        })
    }

    /// Persists stable IDs in display order and the active workspace ID.
    pub fn save_workspace_registry(
        &self,
        ordered_ids: &[u64],
        active_id: u64,
        next_id: u64,
    ) -> io::Result<()> {
        if !(1..=16).contains(&ordered_ids.len())
            || ordered_ids.iter().any(|id| *id == 0)
            || ordered_ids
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != ordered_ids.len()
            || !ordered_ids.contains(&active_id)
            || next_id <= ordered_ids.iter().copied().max().unwrap_or(0)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid workspace registry",
            ));
        }
        let mut content = String::from("AUREAOS-WORKSPACES\t1\n");
        content.push_str(&format!("active={active_id}\n"));
        content.push_str(&format!("next={next_id}\n"));
        for id in ordered_ids {
            content.push_str(&format!("workspace={id}\n"));
        }
        self.write_atomic_at(&self.path.with_file_name("workspaces.conf"), &content)
    }

    /// Loads tiling settings by stable workspace ID, independent of display order.
    pub fn load_workspace_tiling(
        &self,
    ) -> io::Result<Option<Vec<aurea_desktop_api::tiling::WorkspaceTilingPreference>>> {
        let path = self.path.with_file_name("workspace-tiling.conf");
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        parse_workspace_tiling(&content).map(Some).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid workspace tiling configuration",
            )
        })
    }

    /// Atomically stores one validated tiling preference per stable workspace ID.
    pub fn save_workspace_tiling(
        &self,
        preferences: &[aurea_desktop_api::tiling::WorkspaceTilingPreference],
    ) -> io::Result<()> {
        use std::collections::HashSet;
        if !(1..=16).contains(&preferences.len()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "workspace tiling count must be between 1 and 16",
            ));
        }
        let mut ids = HashSet::new();
        let mut content = String::from("AUREAOS-WORKSPACE-TILING\t1\n");
        for preference in preferences {
            let settings = preference.settings;
            if preference.workspace_id == 0
                || !ids.insert(preference.workspace_id)
                || !(100..=900).contains(&settings.master_ratio)
                || settings.gap > 128
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid workspace tiling preference",
                ));
            }
            let mode = match settings.mode {
                aurea_desktop_api::tiling::TilingMode::Automatic => "automatic",
                aurea_desktop_api::tiling::TilingMode::Manual => "manual",
                aurea_desktop_api::tiling::TilingMode::Stacking => "stacking",
                aurea_desktop_api::tiling::TilingMode::Floating => "floating",
            };
            let axis = match settings.axis {
                aurea_desktop_api::tiling::TilingAxis::Horizontal => "horizontal",
                aurea_desktop_api::tiling::TilingAxis::Vertical => "vertical",
            };
            content.push_str(&format!(
                "workspace\t{}\t{}\t{}\t{}\t{}\t{}\n",
                preference.workspace_id,
                mode,
                axis,
                settings.master_ratio,
                settings.gap,
                u8::from(preference.automatic_enabled)
            ));
        }
        self.write_atomic_at(&self.path.with_file_name("workspace-tiling.conf"), &content)
    }

    /// Persists the legacy single-wallpaper preference format.
    ///
    /// Kept for callers that still manage one global desktop background.
    pub fn save(&self, preferences: &WallpaperPreferences) -> io::Result<()> {
        let path = preferences.image_path().unwrap_or("");
        let mode = encode_mode(preferences.scale_mode());
        let escaped_path = encode_path(path);
        self.write_atomic(&format!("path={escaped_path}\nmode={mode}\n"))
    }
}

fn encode_path(path: &str) -> String {
    path.replace('\\', "\\\\").replace('\n', "\\n")
}

fn encode_mode(mode: WallpaperScaleMode) -> &'static str {
    match mode {
        WallpaperScaleMode::Fill => "fill",
        WallpaperScaleMode::Fit => "fit",
        WallpaperScaleMode::Stretch => "stretch",
        WallpaperScaleMode::Center => "center",
    }
}

fn parse_workspace_tiling(
    content: &str,
) -> Option<Vec<aurea_desktop_api::tiling::WorkspaceTilingPreference>> {
    use aurea_desktop_api::tiling::{
        TilingAxis, TilingMode, WorkspaceTilingPreference, WorkspaceTilingSettings,
    };
    use std::collections::HashSet;
    let mut lines = content.lines();
    if lines.next()? != "AUREAOS-WORKSPACE-TILING\t1" {
        return None;
    }
    let mut ids = HashSet::new();
    let mut preferences = Vec::new();
    for line in lines {
        let fields = line.split('\t').collect::<Vec<_>>();
        if fields.len() != 7 || fields[0] != "workspace" {
            return None;
        }
        let id = fields[1].parse::<u64>().ok()?;
        if id == 0 || !ids.insert(id) {
            return None;
        }
        let mode = match fields[2] {
            "automatic" => TilingMode::Automatic,
            "manual" => TilingMode::Manual,
            "stacking" => TilingMode::Stacking,
            "floating" => TilingMode::Floating,
            _ => return None,
        };
        let axis = match fields[3] {
            "horizontal" => TilingAxis::Horizontal,
            "vertical" => TilingAxis::Vertical,
            _ => return None,
        };
        let ratio = fields[4].parse::<u16>().ok()?;
        let gap = fields[5].parse::<u16>().ok()?;
        let automatic_enabled = match fields[6] {
            "1" => true,
            "0" => false,
            _ => return None,
        };
        let settings = WorkspaceTilingSettings::new(mode, axis, ratio, gap)?;
        preferences.push(WorkspaceTilingPreference::new(
            id,
            settings,
            automatic_enabled,
        )?);
    }
    if !(1..=16).contains(&preferences.len()) {
        return None;
    }
    Some(preferences)
}

fn parse_workspace_registry(content: &str) -> Option<(Vec<u64>, u64, u64)> {
    let mut lines = content.lines();
    if lines.next()? != "AUREAOS-WORKSPACES\t1" {
        return None;
    }
    let active = lines.next()?.strip_prefix("active=")?.parse::<u64>().ok()?;
    let next_id = lines.next()?.strip_prefix("next=")?.parse::<u64>().ok()?;
    let ids = lines
        .map(|line| line.strip_prefix("workspace=")?.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if !(1..=16).contains(&ids.len())
        || ids.iter().any(|id| *id == 0)
        || ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != ids.len()
        || !ids.contains(&active)
        || next_id <= ids.iter().copied().max().unwrap_or(0)
    {
        return None;
    }
    Some((ids, active, next_id))
}

fn parse_workspace_preferences(content: &str) -> Option<Vec<WallpaperPreferences>> {
    if content.lines().any(|line| line.starts_with("workspace.")) {
        let mut entries: Vec<Option<WallpaperPreferences>> = Vec::new();
        let mut paths = Vec::new();
        let mut modes = Vec::new();
        for line in content.lines() {
            let (key, value) = line.split_once('=')?;
            let rest = key.strip_prefix("workspace.")?;
            let (index, field) = rest.split_once('.')?;
            let index: usize = index.parse().ok()?;
            if index >= 16 {
                return None;
            }
            if entries.len() <= index {
                entries.resize_with(index + 1, || None);
                paths.resize(index + 1, false);
                modes.resize(index + 1, false);
            }
            let preferences = entries[index].get_or_insert_with(WallpaperPreferences::default);
            match field {
                "path" if !paths[index] => {
                    preferences.set_image_path(Some(decode_path(value)?));
                    paths[index] = true;
                }
                "mode" if !modes[index] => {
                    preferences.set_scale_mode(parse_mode(value)?);
                    modes[index] = true;
                }
                _ => return None,
            }
        }
        if entries.is_empty()
            || paths
                .iter()
                .zip(modes.iter())
                .any(|(path, mode)| !path || !mode)
            || entries.iter().any(Option::is_none)
        {
            return None;
        }
        return Some(entries.into_iter().map(Option::unwrap).collect());
    }
    let legacy = parse_preferences(content)?;
    Some(
        (0..4)
            .map(|_| {
                let mut preferences = WallpaperPreferences::default();
                preferences.set_image_path(legacy.image_path().map(str::to_owned));
                preferences.set_scale_mode(legacy.scale_mode());
                preferences
            })
            .collect(),
    )
}

fn parse_mode(value: &str) -> Option<WallpaperScaleMode> {
    Some(match value {
        "fill" => WallpaperScaleMode::Fill,
        "fit" => WallpaperScaleMode::Fit,
        "stretch" => WallpaperScaleMode::Stretch,
        "center" => WallpaperScaleMode::Center,
        _ => return None,
    })
}

fn decode_path(value: &str) -> Option<String> {
    let mut decoded = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            decoded.push(character);
            continue;
        }
        match characters.next()? {
            '\\' => decoded.push('\\'),
            'n' => decoded.push('\n'),
            _ => return None,
        }
    }
    Some(decoded)
}

fn parse_preferences(content: &str) -> Option<WallpaperPreferences> {
    let mut path = None;
    let mut mode = None;
    for line in content.lines() {
        let (key, value) = line.split_once('=')?;
        match key {
            "path" if path.is_none() => {
                let mut decoded = String::with_capacity(value.len());
                let mut characters = value.chars();
                while let Some(character) = characters.next() {
                    if character != '\\' {
                        decoded.push(character);
                        continue;
                    }
                    match characters.next()? {
                        '\\' => decoded.push('\\'),
                        'n' => decoded.push('\n'),
                        _ => return None,
                    }
                }
                path = Some(decoded);
            }
            "mode" if mode.is_none() => {
                mode = Some(match value {
                    "fill" => WallpaperScaleMode::Fill,
                    "fit" => WallpaperScaleMode::Fit,
                    "stretch" => WallpaperScaleMode::Stretch,
                    "center" => WallpaperScaleMode::Center,
                    _ => return None,
                });
            }
            _ => return None,
        }
    }
    let mut preferences = WallpaperPreferences::default();
    preferences.set_image_path(Some(path?));
    preferences.set_scale_mode(mode?);
    Some(preferences)
}

#[cfg(test)]
#[path = "../tests/unit/wallpaper_preferences_store_tests.rs"]
mod tests;

impl aurea_desktop_api::desktop::WallpaperPreferencesSink for WallpaperPreferencesStore {
    fn load_workspace_registry(&self) -> Result<Option<(Vec<u64>, u64, u64)>, String> {
        WallpaperPreferencesStore::load_workspace_registry(self).map_err(|error| error.to_string())
    }

    fn save_workspaces(&self, preferences: &[WallpaperPreferences]) -> Result<(), String> {
        WallpaperPreferencesStore::save_workspaces(self, preferences)
            .map_err(|error| error.to_string())
    }

    fn save_workspace_registry(
        &self,
        ordered_ids: &[u64],
        active_id: u64,
        next_id: u64,
    ) -> Result<(), String> {
        WallpaperPreferencesStore::save_workspace_registry(self, ordered_ids, active_id, next_id)
            .map_err(|error| error.to_string())
    }

    fn load_workspace_tiling(
        &self,
    ) -> Result<Option<Vec<aurea_desktop_api::tiling::WorkspaceTilingPreference>>, String> {
        WallpaperPreferencesStore::load_workspace_tiling(self).map_err(|error| error.to_string())
    }

    fn save_workspace_tiling(
        &self,
        preferences: &[aurea_desktop_api::tiling::WorkspaceTilingPreference],
    ) -> Result<(), String> {
        WallpaperPreferencesStore::save_workspace_tiling(self, preferences)
            .map_err(|error| error.to_string())
    }
}
