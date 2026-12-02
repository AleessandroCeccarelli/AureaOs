// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic view model for per-workspace wallpaper settings.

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
    pub selected_wallpaper: Option<String>,
    pub placement: WallpaperPlacement,
}

/// Settings view state shared by input and rendering adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallpaperSettingsView {
    active_workspace: usize,
    workspaces: [WorkspaceWallpaperSettings; WORKSPACE_COUNT],
    choices: Vec<WallpaperChoice>,
}

impl WallpaperSettingsView {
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
        WallpaperChoice, WallpaperPlacement, WallpaperSettingsView, WorkspaceWallpaperSettings,
        WORKSPACE_COUNT,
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
