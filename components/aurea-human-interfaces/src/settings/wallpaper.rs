// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic view model for per-workspace wallpaper settings.

use aurea_desktop_api::desktop::{WallpaperPreferences, WallpaperScaleMode};

use crate::{
    controls::{ControlId, ControlRole, Widget},
    geometry::Rect,
};

pub const INITIAL_WORKSPACE_COUNT: usize = 4;
pub const MAX_WORKSPACE_COUNT: usize = 16;

/// Wallpaper placement offered by the settings view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WallpaperPlacement {
    #[default]
    Fill,
    Fit,
    Stretch,
    Center,
}

/// A selectable wallpaper source shown in the settings view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallpaperChoice {
    pub id: String,
    pub title: String,
    pub source_path: String,
}

/// Editable settings for one virtual workspace.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkspaceWallpaperSettings {
    /// A known choice ID, or the original path when it is not in the bundled catalog.
    pub selected_wallpaper: Option<String>,
    pub placement: WallpaperPlacement,
}

impl From<WallpaperScaleMode> for WallpaperPlacement {
    fn from(mode: WallpaperScaleMode) -> Self {
        match mode {
            WallpaperScaleMode::Fill => Self::Fill,
            WallpaperScaleMode::Fit => Self::Fit,
            WallpaperScaleMode::Stretch => Self::Stretch,
            WallpaperScaleMode::Center => Self::Center,
        }
    }
}

impl From<WallpaperPlacement> for WallpaperScaleMode {
    fn from(mode: WallpaperPlacement) -> Self {
        match mode {
            WallpaperPlacement::Fill => Self::Fill,
            WallpaperPlacement::Fit => Self::Fit,
            WallpaperPlacement::Stretch => Self::Stretch,
            WallpaperPlacement::Center => Self::Center,
        }
    }
}

impl WorkspaceWallpaperSettings {
    pub fn from_preferences(
        preferences: &WallpaperPreferences,
        choices: &[WallpaperChoice],
    ) -> Self {
        let selected_wallpaper = preferences.image_path().map(|path| {
            choices
                .iter()
                .find(|choice| choice.source_path == path)
                .map(|choice| choice.id.clone())
                .unwrap_or_else(|| path.to_owned())
        });
        Self {
            selected_wallpaper,
            placement: preferences.scale_mode().into(),
        }
    }

    pub fn to_preferences(&self, choices: &[WallpaperChoice]) -> WallpaperPreferences {
        let mut preferences = WallpaperPreferences::default();
        let path = self.selected_wallpaper.as_deref().map(|selected| {
            choices
                .iter()
                .find(|choice| choice.id == selected)
                .map(|choice| choice.source_path.clone())
                .unwrap_or_else(|| selected.to_owned())
        });
        preferences.set_image_path(path);
        preferences.set_scale_mode(self.placement.into());
        preferences
    }
}

/// Settings view state shared by input and rendering adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallpaperSettingsView {
    active_workspace: usize,
    workspaces: Vec<WorkspaceWallpaperSettings>,
    choices: Vec<WallpaperChoice>,
}

impl WallpaperSettingsView {
    /// Creates a view from the persisted per-workspace preference snapshot.
    pub fn from_preferences(
        preferences: &[WallpaperPreferences],
        choices: Vec<WallpaperChoice>,
    ) -> Self {
        let workspaces = preferences
            .iter()
            .take(MAX_WORKSPACE_COUNT)
            .map(|preference| WorkspaceWallpaperSettings::from_preferences(preference, &choices))
            .collect();
        Self::new(workspaces, choices)
    }

    /// Converts the edited view back to the persistent desktop API contract.
    pub fn to_preferences(&self) -> Vec<WallpaperPreferences> {
        self.workspaces
            .iter()
            .map(|workspace| workspace.to_preferences(&self.choices))
            .collect()
    }

    pub fn new(workspaces: Vec<WorkspaceWallpaperSettings>, choices: Vec<WallpaperChoice>) -> Self {
        Self {
            active_workspace: 0,
            workspaces,
            choices,
        }
    }

    pub fn active_workspace(&self) -> usize {
        self.active_workspace
    }

    pub fn select_workspace(&mut self, workspace: usize) -> bool {
        if workspace >= self.workspaces.len() {
            return false;
        }
        self.active_workspace = workspace;
        true
    }

    pub fn workspace(&self, workspace: usize) -> Option<&WorkspaceWallpaperSettings> {
        self.workspaces.get(workspace)
    }

    pub fn workspaces(&self) -> &[WorkspaceWallpaperSettings] {
        &self.workspaces
    }

    pub fn choices(&self) -> &[WallpaperChoice] {
        &self.choices
    }

    /// Adds the default wallpaper profile for a newly created workspace.
    pub fn append_workspace(&mut self) -> bool {
        if self.workspaces.len() >= MAX_WORKSPACE_COUNT {
            return false;
        }
        self.workspaces.push(WorkspaceWallpaperSettings::default());
        self.active_workspace = self.workspaces.len() - 1;
        true
    }

    /// Removes one workspace profile and selects the caller's replacement index.
    pub fn remove_workspace(&mut self, workspace: usize, replacement: usize) -> bool {
        if self.workspaces.len() <= 1
            || workspace >= self.workspaces.len()
            || replacement >= self.workspaces.len() - 1
        {
            return false;
        }
        self.workspaces.remove(workspace);
        self.active_workspace = replacement;
        true
    }

    pub fn select_wallpaper(&mut self, id: &str) -> bool {
        if !self.choices.iter().any(|choice| choice.id == id) {
            return false;
        }
        self.workspaces[self.active_workspace].selected_wallpaper = Some(id.to_owned());
        true
    }

    pub fn set_placement(&mut self, placement: WallpaperPlacement) {
        self.workspaces[self.active_workspace].placement = placement;
    }

    /// Activates a semantic control emitted by the Personalization layout.
    ///
    /// IDs 100..103 select a workspace, 200+ select a wallpaper choice and
    /// 300..303 select its placement. Unknown IDs are ignored.
    pub fn activate_control(&mut self, id: ControlId) -> bool {
        match id.0 {
            100..116 => self.select_workspace((id.0 - 100) as usize),
            200..300 => {
                let Some(choice) = self.choices.get((id.0 - 200) as usize) else {
                    return false;
                };
                let selected = choice.id.clone();
                self.select_wallpaper(&selected)
            }
            300..=303 => {
                let placement = match id.0 - 300 {
                    0 => WallpaperPlacement::Fill,
                    1 => WallpaperPlacement::Fit,
                    2 => WallpaperPlacement::Stretch,
                    3 => WallpaperPlacement::Center,
                    _ => return false,
                };
                self.set_placement(placement);
                true
            }
            _ => false,
        }
    }

    /// Builds the keyboard/accessibility order for the workspace selector.
    pub fn workspace_widgets(&self, origin: (i32, i32)) -> Vec<Widget> {
        (0..self.workspaces.len())
            .map(|index| {
                let mut widget = Widget::new(
                    ControlId(100 + index as u64),
                    ControlRole::RadioOption,
                    format!("Desktop {}", index + 1),
                    Rect::new(origin.0 + index as i32 * 112, origin.1, 104, 36),
                )
                .with_description(format!("Seleziona le preferenze del desktop {}", index + 1))
                .with_focus_order(index as u16);
                widget.state.selected = self.active_workspace == index;
                widget
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/settings/wallpaper_tests.rs"]
mod tests;
