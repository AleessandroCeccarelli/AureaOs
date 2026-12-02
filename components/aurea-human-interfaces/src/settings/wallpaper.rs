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

pub const WORKSPACE_COUNT: usize = 4;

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
    workspaces: [WorkspaceWallpaperSettings; WORKSPACE_COUNT],
    choices: Vec<WallpaperChoice>,
}

impl WallpaperSettingsView {
    /// Creates a view from the persisted four-workspace preference snapshot.
    pub fn from_preferences(
        preferences: &[WallpaperPreferences; WORKSPACE_COUNT],
        choices: Vec<WallpaperChoice>,
    ) -> Self {
        let workspaces = std::array::from_fn(|index| {
            WorkspaceWallpaperSettings::from_preferences(&preferences[index], &choices)
        });
        Self::new(workspaces, choices)
    }

    /// Converts the edited view back to the persistent desktop API contract.
    pub fn to_preferences(&self) -> [WallpaperPreferences; WORKSPACE_COUNT] {
        std::array::from_fn(|index| self.workspaces[index].to_preferences(&self.choices))
    }

    pub fn new(
        workspaces: [WorkspaceWallpaperSettings; WORKSPACE_COUNT],
        choices: Vec<WallpaperChoice>,
    ) -> Self {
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
        if workspace >= WORKSPACE_COUNT {
            return false;
        }
        self.active_workspace = workspace;
        true
    }

    pub fn workspace(&self, workspace: usize) -> Option<&WorkspaceWallpaperSettings> {
        self.workspaces.get(workspace)
    }

    pub fn workspaces(&self) -> &[WorkspaceWallpaperSettings; WORKSPACE_COUNT] {
        &self.workspaces
    }

    pub fn choices(&self) -> &[WallpaperChoice] {
        &self.choices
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
            100..=103 => self.select_workspace((id.0 - 100) as usize),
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
    pub fn workspace_widgets(&self, origin: (i32, i32)) -> [Widget; WORKSPACE_COUNT] {
        std::array::from_fn(|index| {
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
    }
}

#[cfg(test)]
mod tests {
    use super::{
        WORKSPACE_COUNT, WallpaperChoice, WallpaperPlacement, WallpaperSettingsView,
        WorkspaceWallpaperSettings,
    };

    fn view() -> WallpaperSettingsView {
        WallpaperSettingsView::new(
            std::array::from_fn(|_| WorkspaceWallpaperSettings::default()),
            vec![
                WallpaperChoice {
                    id: "blue-flow".into(),
                    title: "Flusso blu".into(),
                    source_path: "/usr/share/aureaos/wallpapers/aureaos-blue-flow.jpg".into(),
                },
                WallpaperChoice {
                    id: "warm-sand".into(),
                    title: "Sabbia calda".into(),
                    source_path: "/usr/share/aureaos/wallpapers/aureaos-warm-sand.jpg".into(),
                },
            ],
        )
    }

    #[test]
    fn persisted_preferences_round_trip_through_the_view_model() {
        let settings = view();
        let mut preference = aurea_desktop_api::desktop::WallpaperPreferences::default();
        preference.set_image_path(Some(
            "/usr/share/aureaos/wallpapers/aureaos-warm-sand.jpg".into(),
        ));
        preference.set_scale_mode(aurea_desktop_api::desktop::WallpaperScaleMode::Fit);
        let workspace =
            super::WorkspaceWallpaperSettings::from_preferences(&preference, settings.choices());
        assert_eq!(workspace.selected_wallpaper.as_deref(), Some("warm-sand"));
        assert_eq!(workspace.to_preferences(settings.choices()), preference);
    }

    #[test]
    fn full_view_round_trips_all_four_persisted_workspaces() {
        let choices = view().choices().to_vec();
        let preferences = std::array::from_fn(|index| {
            let mut preference = aurea_desktop_api::desktop::WallpaperPreferences::default();
            if index % 2 == 0 {
                preference.set_image_path(Some(
                    "/usr/share/aureaos/wallpapers/aureaos-blue-flow.jpg".into(),
                ));
            }
            preference.set_scale_mode(if index == 2 {
                aurea_desktop_api::desktop::WallpaperScaleMode::Center
            } else {
                aurea_desktop_api::desktop::WallpaperScaleMode::Fill
            });
            preference
        });
        let settings = WallpaperSettingsView::from_preferences(&preferences, choices);
        assert_eq!(settings.to_preferences(), preferences);
    }

    #[test]
    fn workspace_preferences_are_independent() {
        let mut settings = view();
        assert!(settings.select_workspace(1));
        assert!(settings.select_wallpaper("warm-sand"));
        settings.set_placement(WallpaperPlacement::Fit);
        assert!(settings.select_workspace(0));
        assert!(settings.select_wallpaper("blue-flow"));

        assert_eq!(
            settings.workspace(0).unwrap().selected_wallpaper.as_deref(),
            Some("blue-flow")
        );
        assert_eq!(
            settings.workspace(1).unwrap().selected_wallpaper.as_deref(),
            Some("warm-sand")
        );
        assert_eq!(
            settings.workspace(1).unwrap().placement,
            WallpaperPlacement::Fit
        );
    }

    #[test]
    fn invalid_workspace_and_unknown_wallpaper_are_rejected() {
        let mut settings = view();
        assert!(!settings.select_workspace(WORKSPACE_COUNT));
        assert!(!settings.select_wallpaper("not-installed"));
        assert_eq!(settings.active_workspace(), 0);
    }

    #[test]
    fn workspace_selector_has_stable_accessible_focus_order() {
        let settings = view();
        let widgets = settings.workspace_widgets((16, 48));
        assert_eq!(widgets[0].focus_order.unwrap().0, 0);
        assert_eq!(widgets[3].focus_order.unwrap().0, 3);
        assert!(widgets[0].state.selected);
        assert!(!widgets[1].state.selected);
    }
}
