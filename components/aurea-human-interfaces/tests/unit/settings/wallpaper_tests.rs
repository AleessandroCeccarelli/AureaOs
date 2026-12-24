// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from components/aurea-human-interfaces/src/settings/wallpaper.rs.
use super::{
    MAX_WORKSPACE_COUNT, WallpaperChoice, WallpaperPlacement, WallpaperSettingsView,
    WorkspaceWallpaperSettings,
};

fn view() -> WallpaperSettingsView {
    WallpaperSettingsView::new(
        vec![WorkspaceWallpaperSettings::default(); 4],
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
fn full_view_round_trips_dynamic_persisted_workspaces() {
    let choices = view().choices().to_vec();
    let preferences: Vec<_> = (0..6)
        .map(|index| {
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
        })
        .collect();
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
    assert!(!settings.select_workspace(MAX_WORKSPACE_COUNT));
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

#[test]
fn workspace_selector_scales_to_the_supported_maximum() {
    let settings = WallpaperSettingsView::new(
        vec![WorkspaceWallpaperSettings::default(); MAX_WORKSPACE_COUNT],
        Vec::new(),
    );
    let widgets = settings.workspace_widgets((0, 0));
    assert_eq!(widgets.len(), MAX_WORKSPACE_COUNT);
    assert_eq!(widgets[15].focus_order.unwrap().0, 15);
}

#[test]
fn wallpaper_settings_profiles_follow_workspace_creation_and_removal() {
    let mut settings = view();
    assert!(settings.append_workspace());
    assert_eq!(settings.workspaces().len(), 5);
    assert_eq!(settings.active_workspace(), 4);
    assert!(settings.remove_workspace(1, 3));
    assert_eq!(settings.workspaces().len(), 4);
    assert_eq!(settings.active_workspace(), 3);
    for _ in 0..12 {
        assert!(settings.append_workspace());
    }
    assert_eq!(settings.workspaces().len(), MAX_WORKSPACE_COUNT);
    assert!(!settings.append_workspace());
    for _ in 0..15 {
        let active = settings.active_workspace();
        assert!(settings.remove_workspace(active, 0));
    }
    assert_eq!(settings.workspaces().len(), 1);
    assert!(!settings.remove_workspace(0, 0));
}
