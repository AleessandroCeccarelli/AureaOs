// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from components/aurea-human-interfaces/src/layout.rs.
use super::{PersonalizationLayout, Viewport};
use crate::{
    geometry::{Point, Size},
    settings::wallpaper::{WallpaperChoice, WallpaperSettingsView, WorkspaceWallpaperSettings},
};

fn view() -> WallpaperSettingsView {
    WallpaperSettingsView::new(
        vec![WorkspaceWallpaperSettings::default(); 4],
        vec![
            WallpaperChoice {
                id: "blue".into(),
                title: "Blu".into(),
                source_path: "/blue.jpg".into(),
            },
            WallpaperChoice {
                id: "sand".into(),
                title: "Sabbia".into(),
                source_path: "/sand.jpg".into(),
            },
        ],
    )
}

#[test]
fn layout_is_centered_and_constrained_to_the_output() {
    let layout = PersonalizationLayout::wallpaper(
        &view(),
        Viewport {
            size: Size::new(1920, 1080),
        },
    )
    .unwrap();
    assert_eq!(layout.panel.size.width, 760);
    assert!(layout.panel.origin.x > 0);
    assert!(layout.panel.origin.y > 0);
    assert!(layout.panel.origin.x as u32 + layout.panel.size.width <= 1920);
}

#[test]
fn small_outputs_are_rejected_instead_of_clipped() {
    assert!(
        PersonalizationLayout::wallpaper(
            &view(),
            Viewport {
                size: Size::new(280, 400)
            },
        )
        .is_none()
    );
}

#[test]
fn selected_workspace_wallpaper_is_marked_for_rendering() {
    let mut settings = view();
    assert!(settings.select_wallpaper("sand"));
    let layout = PersonalizationLayout::wallpaper(
        &settings,
        Viewport {
            size: Size::new(1280, 800),
        },
    )
    .unwrap();
    assert!(
        layout
            .widgets
            .iter()
            .any(|widget| { widget.label == "Sabbia" && widget.state.selected })
    );
    assert!(layout.control_at(Point::new(0, 0)).is_none());
}

#[test]
fn workspace_layout_renders_all_sixteen_desktops() {
    let settings =
        WallpaperSettingsView::new(vec![WorkspaceWallpaperSettings::default(); 16], Vec::new());
    let layout = PersonalizationLayout::wallpaper(
        &settings,
        Viewport {
            size: Size::new(1280, 800),
        },
    )
    .unwrap();
    let workspace_controls = layout
        .widgets
        .iter()
        .filter(|widget| (100..116).contains(&widget.id.0))
        .count();
    assert_eq!(workspace_controls, 16);
}
