// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/window_previews.rs.
use super::{WindowPreviewMode, WindowPreviews};
use crate::desktop::dock::running_apps::{RunningApp, RunningAppGroup};

#[test]
fn hover_group_exposes_every_window_and_preserves_metadata() {
    let group = RunningAppGroup {
        app_id: "org.example.browser".into(),
        windows: vec![
            RunningApp {
                window_id: 10,
                app_id: "org.example.browser".into(),
                title: "First".into(),
                workspace_id: 1,
                workspace: 0,
                focused: true,
                minimized: false,
            },
            RunningApp {
                window_id: 11,
                app_id: "org.example.browser".into(),
                title: "Second".into(),
                workspace_id: 3,
                workspace: 2,
                focused: false,
                minimized: true,
            },
        ],
    };
    let mut previews = WindowPreviews::default();
    let request = previews.hover_group(Some(&group)).unwrap();
    assert_eq!(request.window_count, 2);
    assert_eq!(request.windows[1].window_id, 11);
    assert_eq!(request.windows[1].workspace, 2);
    assert!(request.windows[1].minimized);
}

#[test]
fn leaving_the_application_button_clears_the_group_preview() {
    let group = RunningAppGroup {
        app_id: "org.example.browser".into(),
        windows: vec![RunningApp {
            window_id: 12,
            app_id: "org.example.browser".into(),
            title: "Window".into(),
            workspace_id: 1,
            workspace: 0,
            focused: false,
            minimized: false,
        }],
    };
    let mut previews = WindowPreviews::default();
    assert!(previews.hover_group(Some(&group)).is_some());
    assert!(previews.hover_group(None).is_none());
    assert!(previews.active_group().is_none());
}

#[test]
fn preview_panel_shrinks_cards_to_fit_compact_outputs() {
    let layout =
        super::WindowPreviewPanelLayout::for_group((320.0, 720.0), 650.0, 160.0, 2).unwrap();
    assert_eq!(layout.cards.len(), 2);
    assert!(layout.bounds.x >= 12.0);
    assert!(layout.bounds.x + layout.bounds.width <= 308.0);
    assert!(layout.cards.iter().all(|card| card.width <= 208.0));
    assert!(layout.cards.iter().all(|card| card.x + card.width <= 308.0));
}

#[test]
fn preview_panel_is_omitted_when_output_is_too_narrow() {
    assert!(super::WindowPreviewPanelLayout::for_group((140.0, 720.0), 650.0, 70.0, 1).is_none());
}

#[test]
fn preview_panel_keeps_a_single_horizontal_strip_on_compact_outputs() {
    let layout =
        super::WindowPreviewPanelLayout::for_group((1280.0, 800.0), 720.0, 640.0, 7).unwrap();
    assert_eq!(layout.cards.len(), 7);
    assert_eq!(layout.columns, 7);
    assert_eq!(layout.rows, 1);
    assert!(layout.bounds.x >= 12.0);
    assert!(layout.bounds.x + layout.bounds.width <= 1268.0);
    assert!(layout.bounds.y + layout.bounds.height < 720.0);
    assert!(layout.cards.iter().all(|card| card.width >= 120.0));
}

#[test]
fn preview_panel_caps_large_groups_at_eight_horizontal_cards() {
    let layout =
        super::WindowPreviewPanelLayout::for_group((1920.0, 1080.0), 980.0, 960.0, 12).unwrap();
    assert_eq!(layout.cards.len(), 8);
    assert_eq!(layout.columns, 8);
    assert_eq!(layout.rows, 1);
    assert!(layout.cards.iter().all(|card| card.width >= 120.0));
    assert!(layout.bounds.x >= 12.0);
    assert!(layout.bounds.x + layout.bounds.width <= 1908.0);
}

#[test]
fn preview_panel_stays_open_between_icon_and_preview_surface() {
    let layout =
        super::WindowPreviewPanelLayout::for_group((1280.0, 800.0), 720.0, 640.0, 2).unwrap();
    let trigger = super::WindowPreviewRect {
        x: 620.0,
        y: 720.0,
        width: 40.0,
        height: 60.0,
    };
    assert!(layout.contains_pointer((640.0, 730.0), trigger));
    assert!(layout.contains_pointer((layout.bounds.x + 2.0, layout.bounds.y + 2.0), trigger));
    assert!(!layout.contains_pointer((20.0, 20.0), trigger));
}

#[test]
fn preview_panel_rejects_empty_groups_and_insufficient_vertical_space() {
    assert!(super::WindowPreviewPanelLayout::for_group((1280.0, 800.0), 720.0, 640.0, 0).is_none());
    assert!(super::WindowPreviewPanelLayout::for_group((1280.0, 800.0), 120.0, 640.0, 1).is_none());
}

#[test]
fn disabled_previews_never_return_a_group_request() {
    let mut previews = WindowPreviews::default();
    previews.set_mode(WindowPreviewMode::Disabled);
    assert!(previews.hover_group(None).is_none());
    assert!(previews.active_group().is_none());
}
