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
    /// same preference to all four workspaces.
    pub fn load_workspaces(&self) -> io::Result<[WallpaperPreferences; 4]> {
        let content = match fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(std::array::from_fn(|_| WallpaperPreferences::default()));
            }
            Err(error) => return Err(error),
        };
        parse_workspace_preferences(&content).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "invalid workspace wallpaper configuration")
        })
    }

    /// Persists one preference set per virtual workspace.
    pub fn save_workspaces(&self, preferences: &[WallpaperPreferences; 4]) -> io::Result<()> {
        let mut content = String::new();
        for (index, preference) in preferences.iter().enumerate() {
            let path = preference.image_path().unwrap_or("");
            let escaped_path = path.replace('\\', "\\\\").replace('\n', "\\n");
            let mode = match preference.scale_mode() {
                WallpaperScaleMode::Fill => "fill",
                WallpaperScaleMode::Fit => "fit",
                WallpaperScaleMode::Stretch => "stretch",
                WallpaperScaleMode::Center => "center",
            };
            content.push_str(&format!("workspace.{index}.path={escaped_path}\n"));
            content.push_str(&format!("workspace.{index}.mode={mode}\n"));
        }
        self.write_atomic(&content)
    }

    fn write_atomic(&self, content: &str) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "wallpaper config path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        let temporary = self.path.with_extension(format!("conf.{}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        let result = file.write_all(content.as_bytes()).and_then(|()| file.sync_all());
        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        drop(file);
        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        Ok(())
    }

    /// Persists preferences with a same-directory atomic rename and mode 0600.
    pub fn save(&self, preferences: &WallpaperPreferences) -> io::Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "wallpaper config path has no parent",
            )
        })?;
        fs::create_dir_all(parent)?;
        let temporary = self
            .path
            .with_extension(format!("conf.{}.tmp", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        let path = preferences.image_path().unwrap_or("");
        let mode = match preferences.scale_mode() {
            WallpaperScaleMode::Fill => "fill",
            WallpaperScaleMode::Fit => "fit",
            WallpaperScaleMode::Stretch => "stretch",
            WallpaperScaleMode::Center => "center",
        };
        let escaped_path = path.replace('\\', "\\\\").replace('\n', "\\n");
        let result =
            writeln!(file, "path={escaped_path}\nmode={mode}").and_then(|()| file.sync_all());
        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        drop(file);
        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        Ok(())
    }
}

fn parse_workspace_preferences(content: &str) -> Option<[WallpaperPreferences; 4]> {
    if content.lines().any(|line| line.starts_with("workspace.")) {
        let mut entries: [Option<WallpaperPreferences>; 4] = std::array::from_fn(|_| None);
        let mut paths = [false; 4];
        let mut modes = [false; 4];
        for line in content.lines() {
            let (key, value) = line.split_once('=')?;
            let rest = key.strip_prefix("workspace.")?;
            let (index, field) = rest.split_once('.')?;
            let index: usize = index.parse().ok()?;
            if index >= entries.len() { return None; }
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
        if paths.iter().zip(modes.iter()).any(|(path, mode)| !path || !mode) {
            return None;
        }
        return Some(std::array::from_fn(|index| entries[index].take().unwrap_or_default()));
    }
    let legacy = parse_preferences(content)?;
    Some(std::array::from_fn(|_| {
        let mut preferences = WallpaperPreferences::default();
        preferences.set_image_path(legacy.image_path().map(str::to_owned));
        preferences.set_scale_mode(legacy.scale_mode());
        preferences
    }))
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
mod tests {
    use super::{parse_preferences, parse_workspace_preferences};
    use aurea_desktop_api::desktop::WallpaperScaleMode;

    #[test]
    fn workspace_preferences_are_independent_and_round_trip_escaped_paths() {
        let content = "workspace.0.path=/wallpapers/one.jpg\nworkspace.0.mode=fill\nworkspace.1.path=/wallpapers/two\\\\night.jpg\nworkspace.1.mode=fit\nworkspace.2.path=\nworkspace.2.mode=center\nworkspace.3.path=/wallpapers/four.jpg\nworkspace.3.mode=stretch\n";
        let preferences = parse_workspace_preferences(content).unwrap();
        assert_eq!(preferences[0].image_path(), Some("/wallpapers/one.jpg"));
        assert_eq!(preferences[1].image_path(), Some("/wallpapers/two\\night.jpg"));
        assert_eq!(preferences[1].scale_mode(), WallpaperScaleMode::Fit);
        assert_eq!(preferences[2].image_path(), Some(""));
        assert_eq!(preferences[3].scale_mode(), WallpaperScaleMode::Stretch);
    }

    #[test]
    fn workspace_parser_rejects_missing_and_duplicate_fields() {
        assert!(parse_workspace_preferences("workspace.0.path=/one.jpg\n").is_none());
        assert!(parse_workspace_preferences("workspace.0.path=/one.jpg\nworkspace.0.path=/two.jpg\nworkspace.0.mode=fill\n").is_none());
    }

    #[test]
    fn legacy_preferences_are_applied_to_all_workspaces() {
        let preferences = parse_workspace_preferences("path=/legacy.jpg\nmode=fit\n").unwrap();
        assert!(preferences.iter().all(|entry| entry.image_path() == Some("/legacy.jpg")));
        assert!(preferences.iter().all(|entry| entry.scale_mode() == WallpaperScaleMode::Fit));
    }

    #[test]
    fn round_trip_parser_accepts_paths_and_modes() {
        let preferences =
            parse_preferences("path=/home/user/My\\nWallpapers/image.jpg\nmode=fit\n").unwrap();
        assert_eq!(
            preferences.image_path(),
            Some("/home/user/My\nWallpapers/image.jpg")
        );
        assert_eq!(preferences.scale_mode(), WallpaperScaleMode::Fit);
    }

    #[test]
    fn path_escaping_round_trips_backslashes_and_literal_escape_sequences() {
        let path = "/home/user/Pictures\\notes\\nwallpaper.jpg";
        let mut escaped = String::new();
        for character in path.chars() {
            match character {
                '\\' => escaped.push_str("\\\\"),
                '\n' => escaped.push_str("\\n"),
                other => escaped.push(other),
            }
        }
        let content = format!("path={escaped}\nmode=fill\n");
        let preferences = parse_preferences(&content).unwrap();
        assert_eq!(preferences.image_path(), Some(path));
    }

    #[test]
    fn rejects_unknown_keys_and_modes() {
        assert!(parse_preferences("path=/tmp/a.jpg\nmode=video\n").is_none());
        assert!(parse_preferences("path=/tmp/a.jpg\nmode=fill\nextra=x\n").is_none());
        assert!(parse_preferences("path=/tmp/a.jpg\\q\nmode=fill\n").is_none());
    }
}
