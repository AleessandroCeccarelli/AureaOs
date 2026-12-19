// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/desktop/icon_assets.rs.
use super::{DesktopIconRasterSize, DesktopTrashState, PowerAction, desktop_icon_asset};
use crate::desktop::DesktopTheme;
use aurea_desktop_api::desktop::DesktopManager;

#[test]
fn resolves_context_menu_artwork_from_the_shared_human_interfaces_library() {
    let light = super::desktop_context_menu_asset(DesktopTheme::Light);
    let dark = super::desktop_context_menu_asset(DesktopTheme::Dark);

    assert_eq!(light.key.asset_id, "system:context-menu:light");
    assert_eq!(dark.key.asset_id, "system:context-menu:dark");
    assert_eq!(light.key.pixel_size, 256);
    assert_eq!(dark.key.pixel_size, 256);
    assert!(light.relative_path.ends_with("context-menu-light-256.rgba"));
    assert!(dark.relative_path.ends_with("context-menu-dark-256.rgba"));
}

#[test]
fn launcher_mark_selects_bounded_density_variants() {
    let cases = [
        (1.0, 96),
        (1.25, 128),
        (1.5, 128),
        (1.75, 192),
        (2.0, 192),
        (2.5, 256),
        (3.0, 256),
    ];
    for (scale, expected_size) in cases {
        let asset = super::aurea_launcher_mark_asset(scale);
        assert_eq!(asset.key.pixel_size, expected_size);
        assert_eq!(
            asset.relative_path,
            format!("icons/generated/launcher/aureaos-launcher-symbol-{expected_size}.rgba")
        );
    }
}

#[test]
fn resolves_fluent_settings_symbol_for_theme_and_output_density() {
    let cases = [
        (
            DesktopTheme::Light,
            1.0,
            24,
            "settings-regular-light-24.rgba",
        ),
        (
            DesktopTheme::Light,
            1.5,
            36,
            "settings-regular-light-36.rgba",
        ),
        (DesktopTheme::Dark, 2.0, 48, "settings-regular-dark-48.rgba"),
        (DesktopTheme::Dark, 3.0, 72, "settings-regular-dark-72.rgba"),
    ];

    for (theme, scale, expected_size, expected_path) in cases {
        let asset = super::fluent_settings_symbol_asset(theme, scale);
        assert_eq!(asset.key.pixel_size, expected_size);
        assert_eq!(
            asset.relative_path,
            format!("symbols/generated/settings/{expected_path}")
        );
    }
}

#[test]
fn resolves_semantic_fluent_symbols_to_generated_assets() {
    use aurea_human_interfaces::{SymbolName, SymbolVariant};

    let cases = [
        (
            SymbolName::FolderOpen,
            SymbolVariant::Regular,
            DesktopTheme::Light,
            1.0,
            24,
            "ic_fluent_folder_open_24_regular-light-24.rgba",
            1,
        ),
        (
            SymbolName::FolderOpen,
            SymbolVariant::Filled,
            DesktopTheme::Dark,
            1.5,
            36,
            "ic_fluent_folder_open_24_filled-dark-36.rgba",
            2,
        ),
        (
            SymbolName::WindowClose,
            SymbolVariant::Regular,
            DesktopTheme::Dark,
            2.0,
            48,
            "ic_fluent_dismiss_24_regular-dark-48.rgba",
            2,
        ),
        (
            SymbolName::PreferencesSystem,
            SymbolVariant::Filled,
            DesktopTheme::Light,
            3.0,
            72,
            "ic_fluent_settings_24_filled-light-72.rgba",
            1,
        ),
    ];

    for (symbol, variant, theme, scale, pixels, filename, revision) in cases {
        let asset = super::fluent_symbol_asset(symbol, variant, theme, scale);
        assert_eq!(asset.key.asset_id, symbol.source(variant).source_path);
        assert_eq!(asset.key.revision, revision);
        assert_eq!(asset.key.pixel_size, pixels);
        assert_eq!(
            asset.relative_path,
            format!("symbols/generated/fluent-ui/{filename}")
        );
    }
}

#[test]
fn fluent_symbol_density_falls_back_to_one_x_for_invalid_scale() {
    use aurea_human_interfaces::{SymbolName, SymbolVariant};

    for scale in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
        let asset = super::fluent_symbol_asset(
            SymbolName::Folder,
            SymbolVariant::Regular,
            DesktopTheme::Light,
            scale,
        );
        assert_eq!(asset.key.pixel_size, 24);
        assert!(
            asset
                .relative_path
                .ends_with("ic_fluent_folder_24_regular-light-24.rgba")
        );
    }
}

#[test]
fn launcher_power_controls_resolve_theme_and_output_density() {
    let cases = [
        (
            PowerAction::Shutdown,
            DesktopTheme::Light,
            1.0,
            "launcher-power-shutdown-light-96.rgba",
        ),
        (
            PowerAction::Restart,
            DesktopTheme::Dark,
            1.5,
            "launcher-power-restart-dark-144.rgba",
        ),
        (
            PowerAction::Suspend,
            DesktopTheme::Light,
            2.0,
            "launcher-power-suspend-light-192.rgba",
        ),
        (
            PowerAction::Suspend,
            DesktopTheme::Dark,
            3.0,
            "launcher-power-suspend-dark-288.rgba",
        ),
    ];
    for (action, theme, scale, filename) in cases {
        let asset = super::launcher_power_action_asset(action, theme, scale);
        assert!(asset.relative_path.ends_with(filename));
    }
}

#[test]
fn resolves_every_approved_theme_and_trash_state() {
    let manager = DesktopManager::default();
    let trash = &manager.items()[0];

    for theme in [DesktopTheme::Light, DesktopTheme::Dark] {
        for state in [
            DesktopTrashState::Empty,
            DesktopTrashState::PartiallyFull,
            DesktopTrashState::Full,
        ] {
            let asset =
                desktop_icon_asset(trash, theme, state, 1.0).expect("Trash artwork must resolve");
            assert!(asset.relative_path.starts_with("icons/generated/trash/"));
            assert!(asset.relative_path.ends_with("-64.rgba"));
            assert_eq!(asset.key.pixel_size, 64);
            assert_eq!(asset.key.revision, 1);
        }
    }
}

#[test]
fn selects_the_requested_raster_density() {
    let manager = DesktopManager::default();
    let trash = &manager.items()[0];
    let asset =
        desktop_icon_asset(trash, DesktopTheme::Dark, DesktopTrashState::Empty, 3.0).unwrap();

    assert_eq!(asset.key.pixel_size, 192);
    assert!(asset.relative_path.ends_with("trash-dark-empty-192.rgba"));
}

#[test]
fn selects_the_smallest_raster_that_covers_fractional_output_scale() {
    assert_eq!(
        DesktopIconRasterSize::for_scale(1.0),
        DesktopIconRasterSize::OneX
    );
    assert_eq!(
        DesktopIconRasterSize::for_scale(1.25),
        DesktopIconRasterSize::OneAndHalfX
    );
    assert_eq!(
        DesktopIconRasterSize::for_scale(1.5),
        DesktopIconRasterSize::OneAndHalfX
    );
    assert_eq!(
        DesktopIconRasterSize::for_scale(1.75),
        DesktopIconRasterSize::TwoX
    );
    assert_eq!(
        DesktopIconRasterSize::for_scale(2.0),
        DesktopIconRasterSize::TwoX
    );
    assert_eq!(
        DesktopIconRasterSize::for_scale(2.5),
        DesktopIconRasterSize::ThreeX
    );
    assert_eq!(
        DesktopIconRasterSize::for_scale(f64::NAN),
        DesktopIconRasterSize::OneX
    );
}

#[test]
fn snapshot_validation_rejects_incorrect_rgba_byte_count() {
    let manager = DesktopManager::default();
    let asset = desktop_icon_asset(
        &manager.items()[0],
        DesktopTheme::Light,
        DesktopTrashState::Empty,
        1.0,
    )
    .unwrap();

    assert!(asset.snapshot(&[0; 4]).is_err());
}

#[test]
fn application_menu_rows_resolve_their_fluent_glyph_from_semantic_presentation() {
    use aurea_desktop_api::menus::{ApplicationMenuBar, MenuCategory, MenuCommand, MenuContext};
    use aurea_human_interfaces::{
        ApplicationDropdownLayout, ApplicationDropdownLayoutConfig, ApplicationMenuPresentation,
        MenuItemVisualState, MenuMetrics, localization::Locale,
    };

    let model = ApplicationMenuBar::standard(MenuContext {
        can_undo: true,
        ..MenuContext::default()
    });
    let edit = ApplicationMenuPresentation::new(
        model.menu(MenuCategory::Edit).expect("Edit menu"),
        Locale::Italian,
    );
    let widths = vec![80; edit.groups.iter().map(|group| group.items.len()).sum()];
    let layout = ApplicationDropdownLayout::new(
        &edit,
        ApplicationDropdownLayoutConfig {
            origin: aurea_human_interfaces::Point::new(0, 0),
            width: 420,
            metrics: MenuMetrics::default(),
            measured_label_widths: &widths,
            shortcut_column_width: Some(64),
            group_gap: 8,
        },
    )
    .expect("dropdown layout");
    let undo = layout
        .rows
        .iter()
        .find(|row| row.item.command == MenuCommand::Undo)
        .expect("Undo row");

    let regular_row = aurea_human_interfaces::ApplicationDropdownRowPresentation {
        item: undo.item,
        group_index: undo.group_index,
        layout: undo.layout,
        visual_state: MenuItemVisualState {
            enabled: true,
            ..Default::default()
        },
    };
    let regular = super::application_menu_row_symbol_asset(&regular_row, DesktopTheme::Light, 1.0);
    assert_eq!(
        regular.key.asset_id,
        undo.item
            .symbol
            .source(aurea_human_interfaces::SymbolVariant::Regular)
            .source_path
    );
    assert!(
        regular
            .relative_path
            .ends_with("ic_fluent_edit_24_regular-light-24.rgba")
    );

    let checked_row = aurea_human_interfaces::ApplicationDropdownRowPresentation {
        visual_state: MenuItemVisualState {
            enabled: true,
            checked: true,
            ..Default::default()
        },
        ..regular_row
    };
    let checked = super::application_menu_row_symbol_asset(&checked_row, DesktopTheme::Dark, 2.0);
    assert_eq!(
        checked.key.asset_id,
        undo.item
            .symbol
            .source(aurea_human_interfaces::SymbolVariant::Filled)
            .source_path
    );
    assert!(
        checked
            .relative_path
            .ends_with("ic_fluent_edit_24_filled-dark-48.rgba")
    );
}

#[test]
fn application_menu_category_uses_the_shared_fluent_catalog_and_density() {
    use aurea_desktop_api::menus::MenuCategory;
    use aurea_human_interfaces::{MenuCategoryPresentation, SymbolVariant};

    let category = MenuCategoryPresentation::new(MenuCategory::Navigate);
    let asset = super::application_menu_category_symbol_asset(
        category,
        SymbolVariant::Regular,
        DesktopTheme::Dark,
        1.5,
    );
    assert_eq!(
        asset.key.asset_id,
        category.symbol.source(SymbolVariant::Regular).source_path
    );
    assert_eq!(asset.key.pixel_size, 36);
    assert!(asset.relative_path.ends_with("-dark-36.rgba"));
}

#[test]
fn terminal_application_icon_resolves_theme_and_approved_density() {
    let cases = [
        (
            DesktopTheme::Light,
            1.0,
            "aurea-terminal-symbol-light-64.rgba",
        ),
        (
            DesktopTheme::Light,
            1.5,
            "aurea-terminal-symbol-light-96.rgba",
        ),
        (
            DesktopTheme::Dark,
            2.0,
            "aurea-terminal-symbol-dark-128.rgba",
        ),
        (
            DesktopTheme::Dark,
            3.0,
            "aurea-terminal-symbol-dark-192.rgba",
        ),
    ];

    for (theme, scale, filename) in cases {
        let asset = super::aurea_terminal_application_asset(theme, scale);
        assert_eq!(asset.key.asset_id, "application:aurea-terminal");
        assert_eq!(
            asset.key.pixel_size,
            DesktopIconRasterSize::for_scale(scale).pixels()
        );
        assert!(asset.relative_path.ends_with(filename));
    }
}
