// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/dock.rs.
use super::{DockPresentation, DockPresentationMode, DockPresentationRect};

#[test]
fn style_builds_geometry_for_each_output_size() {
    let style = super::DockPresentationStyle::default();
    let wide = style.presentation((1920.0, 1080.0), true).unwrap();
    assert_eq!(wide.surface.width, 1920.0);
    assert_eq!(wide.surface.y, 1000.0);
    assert_eq!(wide.launcher_mark.y, 990.0);
    assert_eq!(wide.launcher_mark.x, 18.0);
    assert!(wide.launcher_mark.x + wide.launcher_mark.width < wide.terminal_icon_rect().x);
    assert_eq!(wide.surface.y - wide.launcher_mark.y, 10.0);
    assert_eq!(
        wide.launcher_mark.y + wide.launcher_mark.height - (wide.surface.y + wide.surface.height),
        10.0
    );
    assert!(wide.is_valid((1920.0, 1080.0)));

    let compact = style.presentation((1280.0, 720.0), false).unwrap();
    assert_eq!(compact.surface.width, 1280.0);
    assert!(!compact.visible);
    assert!(compact.is_valid((1280.0, 720.0)));
}

#[test]
fn style_rejects_outputs_that_cannot_fit_the_dock() {
    let style = super::DockPresentationStyle::default();
    assert!(style.presentation((80.0, 600.0), true).is_none());
    assert!(style.presentation((1280.0, 80.0), true).is_none());
}

fn presentation() -> DockPresentation {
    DockPresentation {
        visible: true,
        mode: DockPresentationMode::Intelligent,
        surface: DockPresentationRect {
            x: 0.0,
            y: 1000.0,
            width: 1920.0,
            height: 68.0,
        },
        launcher_mark: DockPresentationRect {
            x: 18.0,
            y: 990.0,
            width: 88.0,
            height: 88.0,
        },
        surface_rgb: [243, 243, 243],
        surface_opacity: 0.78,
        border_rgb: [255, 255, 255],
        text_rgb: [26, 26, 26],
        corner_radius: 12.0,
        clipboard_history_count: 0,
    }
}

#[test]
fn valid_dock_presentation_fits_the_output() {
    assert!(presentation().is_valid((1920.0, 1080.0)));
}

#[test]
fn invalid_geometry_and_material_are_rejected() {
    let mut dock = presentation();
    dock.surface_opacity = f32::NAN;
    assert!(!dock.is_valid((1920.0, 1080.0)));

    let mut dock = presentation();
    dock.launcher_mark.y = -1.0;
    assert!(!dock.is_valid((1920.0, 1080.0)));
}

#[test]
fn terminal_icon_hit_target_is_canonical_and_inside_the_dock_surface() {
    let mut dock = presentation();
    let icon = dock.terminal_icon_rect();
    assert_eq!(icon.x, 112.0);
    assert_eq!(icon.width, 26.0);
    assert_eq!(icon.height, 26.0);
    assert_eq!(icon.y, dock.surface.y + (dock.surface.height - 26.0) / 2.0);
    assert!(
        dock.surface
            .contains((icon.x + icon.width / 2.0, icon.y + icon.height / 2.0))
    );
    assert!(dock.is_valid((1920.0, 1080.0)));
    assert_eq!(dock.clipboard_history_badge_rect(), None);
    dock.clipboard_history_count = 4;
    let badge = dock.clipboard_history_badge_rect().unwrap();
    let quick_controls = dock.system_control_hit_rect(super::DockSystemControl::Volume);
    assert!(
        dock.surface
            .contains((badge.x + badge.width / 2.0, badge.y + badge.height / 2.0))
    );
    assert!(badge.x + badge.width <= quick_controls.x);
    assert!(badge.x < quick_controls.x);
    assert_eq!(quick_controls.x - (badge.x + badge.width), 6.0);
    let center_right = dock.surface.x + dock.surface.width - 300.0;
    assert!(
        badge.x >= center_right,
        "badge must stay outside the running-app viewport"
    );
}

#[test]
fn system_area_controls_have_fixed_non_overlapping_targets_and_settings_destinations() {
    use super::DockSystemControl as Control;
    use crate::desktop_interaction::SettingsSection;

    let dock = presentation();
    let controls = [
        Control::Volume,
        Control::Network,
        Control::Bluetooth,
        Control::Clock,
    ];
    let expected = [
        SettingsSection::Sound,
        SettingsSection::Network,
        SettingsSection::BluetoothDevices,
        SettingsSection::General,
    ];
    for (index, control) in controls.into_iter().enumerate() {
        let icon = dock.system_control_icon_rect(control);
        let hit = dock.system_control_hit_rect(control);
        assert_eq!(icon.width, 20.0);
        assert_eq!(icon.height, 20.0);
        assert_eq!(hit.width, 40.0);
        assert_eq!(hit.height, 40.0);
        assert!(hit.contains((icon.x + 10.0, icon.y + 10.0)));
        assert_eq!(control.settings_section(), expected[index]);
        assert!(hit.x >= dock.surface.width - 282.0);
        assert!(hit.x + hit.width <= dock.surface.width);
    }
    for pair in controls.windows(2) {
        let first = dock.system_control_hit_rect(pair[0]);
        let second = dock.system_control_hit_rect(pair[1]);
        assert!(first.x + first.width <= second.x);
    }
}

#[test]
fn running_application_icons_are_larger_and_stay_inside_the_center_zone() {
    let dock = presentation();
    let icon = dock.running_application_icon_rect(0, 1, 0.0).unwrap();
    assert_eq!(icon.width, 40.0);
    assert!(icon.x >= 208.0);
    assert!(icon.x + icon.width <= dock.surface.width - 260.0);
    assert!(icon.x > dock.terminal_icon_rect().x);
}

#[test]
fn running_application_overflow_scrolls_without_moving_fixed_zones() {
    let dock = presentation();
    let first = dock.running_application_icon_rect(4, 40, 0.0).unwrap();
    let after_scroll = dock.running_application_icon_rect(4, 40, 200.0).unwrap();
    assert_eq!(first.width, after_scroll.width);
    assert!(after_scroll.x < first.x);
    assert_eq!(dock.terminal_icon_rect().x, 112.0);
    assert_eq!(dock.launcher_mark.x, 18.0);
}

#[test]
fn pointer_target_includes_the_oversized_launcher_mark() {
    let dock = presentation();
    // Inside the launcher mark, above the Dock surface.
    assert!(dock.contains_pointer((62.0, 995.0)));
    // Inside the Dock surface (y 1000..1068).
    assert!(dock.contains_pointer((960.0, 1035.0)));
    // The bottom inset below the surface belongs to neither the Dock nor the mark.
    assert!(!dock.contains_pointer((960.0, 1075.0)));
}

#[test]
fn hidden_dock_does_not_claim_pointer_space() {
    let mut dock = presentation();
    dock.visible = false;
    assert!(!dock.contains_pointer((24.0, 1030.0)));
}


#[test]
fn quaero_has_a_fixed_right_zone_target_before_clipboard_and_system_controls() {
    let mut presentation = super::DockPresentationStyle::default()
        .presentation((1920.0, 1080.0), true)
        .unwrap();
    presentation.clipboard_history_count = 1;
    let quaero = presentation.quaero_icon_rect();
    let hit = presentation.quaero_hit_rect();
    let clipboard = presentation.clipboard_history_badge_rect().unwrap();
    let volume = presentation.system_control_hit_rect(super::DockSystemControl::Volume);

    assert_eq!(quaero.width, 26.0);
    assert_eq!(quaero.height, 26.0);
    assert_eq!(hit.width, 40.0);
    assert_eq!(hit.height, 40.0);
    assert!(hit.x + hit.width <= clipboard.x);
    assert!(clipboard.x + clipboard.width <= volume.x);
    assert!(quaero.x > 0.0);
    assert!(quaero.x + quaero.width < presentation.surface.x + presentation.surface.width);
}
