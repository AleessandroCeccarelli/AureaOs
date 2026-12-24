// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused desktop presentation operations for Smithay outputs.

use super::*;
use super::panel_density;

impl SmithayDrmOutput {
    pub(in crate::drm::smithay_output) fn prepare_active_panel_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let quick_settings_motion = scene.dock_quick_settings_presentation();
        let panel = match scene.active_panel() {
            Some(panel) => Some(panel),
            None if quick_settings_motion.visible => Some(DesktopPanelKind::DockQuickSettings),
            None => None,
        };
        let Some(panel) = panel else {
            return Ok(());
        };
        if panel == DesktopPanelKind::ContextMenu {
            return Ok(());
        }

        let output_size = (
            i32::try_from(target.width()).map_err(|_| "Output width exceeds GLES bounds")?,
            i32::try_from(target.height()).map_err(|_| "Output height exceeds GLES bounds")?,
        );
        // Snap Layouts is a lightweight placement aid, not a modal overview:
        // keep the live desktop fully visible and do not dim application windows.
        if !matches!(
            panel,
            DesktopPanelKind::SnapLayouts | DesktopPanelKind::DockQuickSettings
        ) {
            let dim_key = DesktopIconTextureKey {
                asset_id: "system:overview-dimmer",
                revision: 1,
                pixel_size: 256,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(dim_key)
            {
                entry.insert(Some(panel_dimmer_snapshot()?));
            }
            let dim_snapshot = self
                .desktop_artwork_snapshots
                .get(&dim_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Overview dimmer snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, dim_key, dim_snapshot.clone())
                .map_err(|error| error.to_string())?;
            if let Some(dimmer) = self.desktop_artwork_cache.render_element(
                &dim_key,
                (0.0, 0.0),
                output_size,
                target.effective_scale(),
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, dimmer.into());
            }
        }

        let power_confirmation = scene.power_confirmation();
        let permission_consent = scene.permission_consent();
        let window_management_preferences = scene.window_management();
        let active_workspace = scene.active_workspace();
        let base_panel_revision = if panel == DesktopPanelKind::SystemSettings {
            ((active_workspace as u64) << 2)
                | (window_management_preferences.snap_enabled as u64)
                | ((window_management_preferences.automatic_tiling_enabled[active_workspace]
                    as u64)
                    << 1)
                | ((scene.settings_section() as u64) << 8)
        } else if panel == DesktopPanelKind::ApplicationPermissionConsent {
            scene.permission_consent().map_or(1, |request| {
                request.request_id
                    ^ request.application_id.bytes().fold(0_u64, |hash, byte| {
                        hash.wrapping_mul(31).wrapping_add(u64::from(byte))
                    })
            })
        } else if panel == DesktopPanelKind::PowerConfirmation {
            power_confirmation.map_or(1, |request| {
                let action = match request.action {
                    PowerAction::Shutdown => 1_u64,
                    PowerAction::Restart => 2,
                    PowerAction::Suspend => 3,
                };
                let state = match request.state {
                    aurea_desktop_api::power::PowerRequestState::AwaitingConfirmation => 1_u64,
                    aurea_desktop_api::power::PowerRequestState::Processing => 2,
                    aurea_desktop_api::power::PowerRequestState::Accepted => 3,
                    aurea_desktop_api::power::PowerRequestState::Cancelled => 4,
                    aurea_desktop_api::power::PowerRequestState::Denied => 5,
                    aurea_desktop_api::power::PowerRequestState::Failed => 6,
                    aurea_desktop_api::power::PowerRequestState::Expired => 7,
                };
                action * 16 + state
            })
        } else {
            1
        };
        let secret_input_revision = scene.secret_input().map_or(0_u64, |input| {
            let id_revision = input.request.id.as_str().bytes().fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
            id_revision ^ (input.entered_bytes as u64).rotate_left(19)
        });
        let bluetooth_revision = format!("{:?}", scene.bluetooth_settings())
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(33).wrapping_add(u64::from(byte))
            });
        let pointing_devices_revision = format!("{:?}", scene.pointing_devices())
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(37).wrapping_add(u64::from(byte))
            });
        let keyboard_layout_revision = format!("{:?}", scene.keyboard_layout_settings())
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(71).wrapping_add(u64::from(byte))
            });
        let keyboard_shortcut_revision = scene.keyboard_shortcut_settings().revision;
        let keyboard_shortcut_capture_revision = scene
            .keyboard_shortcut_capture_id()
            .unwrap_or_default()
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(43).wrapping_add(u64::from(byte))
            });
        let touchscreen_output_choices_revision =
            format!("{:?}", scene.touchscreen_output_choices())
                .bytes()
                .fold(0_u64, |hash, byte| {
                    hash.wrapping_mul(59).wrapping_add(u64::from(byte))
                });
        let touchscreen_all_output_choices_revision =
            format!("{:?}", scene.touchscreen_all_output_choices())
                .bytes()
                .fold(0_u64, |hash, byte| {
                    hash.wrapping_mul(67).wrapping_add(u64::from(byte))
                });
        let touchscreen_output_assignments_revision =
            format!("{:?}", scene.touchscreen_output_assignments())
                .bytes()
                .fold(0_u64, |hash, byte| {
                    hash.wrapping_mul(61).wrapping_add(u64::from(byte))
                });
        let touchscreen_calibration_revision = format!("{:?}", scene.touchscreen_calibrations())
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(53).wrapping_add(u64::from(byte))
            });
        let observed_pointer_buttons_revision = format!("{:?}", scene.observed_pointer_buttons())
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(47).wrapping_add(u64::from(byte))
            });
        let pen_settings_revision = format!("{:?}", scene.pen_settings())
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(41).wrapping_add(u64::from(byte))
            });
        let touchpad_settings_revision = format!("{:?}", scene.touchpad_settings())
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(43).wrapping_add(u64::from(byte))
            });
        let locale_revision = scene
            .locale()
            .language_tag()
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
        let emoji_query_revision = scene
            .emoji_picker_query()
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
        let category_revision = scene
            .emoji_picker_category()
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(37).wrapping_add(u64::from(byte))
            });
        let recents_revision = scene
            .emoji_picker_recents()
            .iter()
            .flat_map(|glyph| glyph.bytes())
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
        let input_availability = scene.emoji_picker_input_availability();
        let input_availability_revision = if panel == DesktopPanelKind::EmojiPicker {
            match input_availability {
                aurea_desktop_api::desktop_interaction::InputMethodAvailability::Unavailable => {
                    0_u64
                }
                aurea_desktop_api::desktop_interaction::InputMethodAvailability::Inactive => 1_u64,
                aurea_desktop_api::desktop_interaction::InputMethodAvailability::Active => 2_u64,
            }
        } else {
            0
        };
        let selection_revision = if panel == DesktopPanelKind::EmojiPicker {
            (scene.emoji_picker_selected_index() as u64).rotate_left(17)
                ^ (scene.emoji_picker_selected_variant_index() as u64).rotate_left(29)
        } else {
            0
        };
        let snap_selection_revision = if panel == DesktopPanelKind::SnapLayouts {
            (scene.snap_layout_selected_index() as u64).rotate_left(41)
        } else {
            0
        };
        let theme_revision = match scene.context_menu_theme() {
            DesktopTheme::Light => 1_u64 << 60,
            DesktopTheme::Dark => 0,
        } ^ ((scene.reduced_transparency() as u64) << 59);
        let panel_revision = base_panel_revision
            ^ u64::from(scene.clipboard_history_enabled()).rotate_left(37)
            ^ notification_settings_revision(scene.notification_settings()).rotate_left(23)
            ^ quick_tiles_revision(scene.quick_tiles()).rotate_left(29)
            ^ quick_sliders_revision(scene.quick_sliders()).rotate_left(41)
            ^ theme_revision
            ^ bluetooth_revision.rotate_left(11)
            ^ pointing_devices_revision.rotate_left(7)
            ^ keyboard_layout_revision.rotate_left(17)
            ^ keyboard_shortcut_revision.rotate_left(23)
            ^ keyboard_shortcut_capture_revision.rotate_left(31)
            ^ (scene.keyboard_settings_tab() as u64).rotate_left(27)
            ^ touchscreen_calibration_revision.rotate_left(19)
            ^ touchscreen_output_choices_revision.rotate_left(31)
            ^ touchscreen_all_output_choices_revision.rotate_left(35)
            ^ (scene.touchscreen_output_page().0 as u64).rotate_left(41)
            ^ (scene.touchscreen_output_page().1 as u64).rotate_left(43)
            ^ touchscreen_output_assignments_revision.rotate_left(27)
            ^ observed_pointer_buttons_revision.rotate_left(13)
            ^ pen_settings_revision.rotate_left(17)
            ^ touchpad_settings_revision.rotate_left(29)
            ^ secret_input_revision.rotate_left(23)
            ^ snap_selection_revision
            ^ (locale_revision << 32)
            ^ emoji_query_revision
            ^ recents_revision
            ^ category_revision
            ^ selection_revision
            ^ (input_availability_revision << 48);
        // Every panel is rasterized at an integer density that covers its
        // physical width, so text and shapes stay sharp on any screen.
        let output_scale = target.effective_scale();
        let physical_width = match panel {
            DesktopPanelKind::DockQuickSettings => {
                let logical = (
                    (f64::from(output_size.0) / output_scale) as f32,
                    (f64::from(output_size.1) / output_scale) as f32,
                );
                let rect = aurea_desktop_api::desktop_interaction::quick_tiles_layout::panel_rect(
                    logical,
                    scene.dock().map(|dock| dock.surface),
                );
                (f64::from(rect.width) * output_scale) as f32
            }
            DesktopPanelKind::SnapLayouts => {
                let logical_width = (f64::from(output_size.0) / output_scale).floor() as i32;
                let logical_height = (f64::from(output_size.1) / output_scale).floor() as i32;
                crate::tiling::snap_layout::snap_layout_panel_rect(logical_width, logical_height)
                    .map_or(0.0, |rect| (f64::from(rect.width) * output_scale) as f32)
            }
            _ => panel_density::modal_panel_physical_width(panel, output_size.0) as f32,
        };
        let raster_scale = panel_density::raster_scale_for(panel, physical_width);
        let panel_revision = panel_revision ^ ((raster_scale as u64) << 52);
        let panel_key = DesktopIconTextureKey {
            asset_id: match panel {
                DesktopPanelKind::Overview => "system:overview-panel",
                DesktopPanelKind::AppExpose => "system:app-expose-panel",
                DesktopPanelKind::SnapLayouts => "system:snap-layouts-panel",
                DesktopPanelKind::SystemSettings => "system:settings-panel",
                DesktopPanelKind::PowerConfirmation => "system:power-confirmation-panel",
                DesktopPanelKind::ApplicationPermissionConsent => {
                    "system:application-permission-consent-panel"
                }
                DesktopPanelKind::EmojiPicker => "system:emoji-picker-panel",
                DesktopPanelKind::DockQuickSettings => "system:dock-quick-settings-panel",
                DesktopPanelKind::RunDialog => "system:run-dialog-panel",
                DesktopPanelKind::ContextMenu => unreachable!(),
            },
            revision: panel_revision,
            pixel_size: if panel == DesktopPanelKind::SystemSettings {
                960
            } else {
                256
            } * raster_scale as u32,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(panel_key)
        {
            entry.insert(Some(overview_panel_snapshot(OverviewPanelSnapshotInput {
                panel,
                power_confirmation,
                permission_consent,
                theme: scene.context_menu_theme(),
                reduced_transparency: scene.reduced_transparency(),
                window_management: window_management_preferences,
                active_workspace,
                settings_section: scene.settings_section(),
                pointing_settings_tab: scene.pointing_settings_tab(),
                keyboard_settings_tab: scene.keyboard_settings_tab(),
                bluetooth: scene.bluetooth_settings(),
                keyboard_layout_settings: scene.keyboard_layout_settings(),
                keyboard_shortcut_settings: scene.keyboard_shortcut_settings(),
                keyboard_shortcut_capture_id: scene.keyboard_shortcut_capture_id(),
                pointing_devices: scene.pointing_devices(),
                touchscreen_output_choices: scene.touchscreen_output_choices(),
                touchscreen_all_output_choices: scene.touchscreen_all_output_choices(),
                touchscreen_output_page: scene.touchscreen_output_page(),
                touchscreen_output_assignments: scene.touchscreen_output_assignments(),
                touchscreen_calibrations: scene.touchscreen_calibrations(),
                pen_settings: scene.pen_settings(),
                touchpad_settings: scene.touchpad_settings(),
                touchpad_gesture_profiles: scene.touchpad_gesture_profiles(),
                pointer_settings: scene.pointer_settings(),
                observed_pointer_buttons: scene.observed_pointer_buttons(),
                secret_input: scene.secret_input(),
                locale: scene.locale(),
                emoji_query: scene.emoji_picker_query(),
                emoji_category: scene.emoji_picker_category(),
                emoji_recents: scene.emoji_picker_recents(),
                emoji_selected_index: scene.emoji_picker_selected_index(),
                emoji_selected_variant_index: scene.emoji_picker_selected_variant_index(),
                input_availability,
                snap_layout_selected_index: scene.snap_layout_selected_index(),
                clipboard_history_enabled: scene.clipboard_history_enabled(),
                notification_settings: scene.notification_settings(),
                quick_tiles: scene.quick_tiles(),
                quick_sliders: scene.quick_sliders(),
                raster_scale,
            })?));
        }
        let panel_snapshot = self
            .desktop_artwork_snapshots
            .get(&panel_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Overview panel snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, panel_key, panel_snapshot.clone())
            .map_err(|error| error.to_string())?;

        let scale = target.effective_scale();
        let (location, panel_size) = if panel == DesktopPanelKind::SnapLayouts {
            if !scale.is_finite() || scale <= 0.0 {
                return Ok(());
            }
            let logical_width = (f64::from(target.width()) / scale).floor() as i32;
            let logical_height = (f64::from(target.height()) / scale).floor() as i32;
            let Some(rect) =
                crate::tiling::snap_layout::snap_layout_panel_rect(logical_width, logical_height)
            else {
                return Ok(());
            };
            (
                (f64::from(rect.x) * scale, f64::from(rect.y) * scale),
                (
                    (f64::from(rect.width) * scale).round().max(1.0) as i32,
                    (f64::from(rect.height) * scale).round().max(1.0) as i32,
                ),
            )
        } else if panel == DesktopPanelKind::DockQuickSettings {
            // Quick Settings is a Dock-owned popover: compact, bottom-anchored,
            // and positioned directly above the floating Dock rather than
            // appearing as a centered application-sized panel.
            let logical_width = f64::from(output_size.0) / target.effective_scale();
            let logical_height = f64::from(output_size.1) / target.effective_scale();
            // The shared layout function keeps drawing and pointer input on
            // the same rectangle.
            let rect = aurea_desktop_api::desktop_interaction::quick_tiles_layout::panel_rect(
                (logical_width as f32, logical_height as f32),
                scene.dock().map(|dock| dock.surface),
            );
            let scale = target.effective_scale();
            (
                (
                    (f64::from(rect.x) * scale).round(),
                    (f64::from(rect.y) * scale).round(),
                ),
                (
                    (f64::from(rect.width) * scale).round().max(1.0) as i32,
                    (f64::from(rect.height) * scale).round().max(1.0) as i32,
                ),
            )
        } else {
            let (width_ratio, height_ratio, max_width) = match panel {
                DesktopPanelKind::SystemSettings => (88_i32, 82_i32, 1280_i32),
                DesktopPanelKind::EmojiPicker => (58_i32, 54_i32, 720_i32),
                _ => (75_i32, 62_i32, 960_i32),
            };
            let width = output_size
                .0
                .saturating_mul(width_ratio)
                .saturating_div(100)
                .min(max_width)
                .max(1);
            let height = width
                .saturating_mul(height_ratio)
                .saturating_div(width_ratio)
                .min(output_size.1.saturating_sub(32).max(1));
            (
                (
                    f64::from((output_size.0 - width) / 2),
                    f64::from((output_size.1 - height) / 2),
                ),
                (width, height),
            )
        };
        let panel_width = panel_size.0;
        let panel_height = panel_size.1;
        let scale = target.effective_scale();
        let (render_location, render_size, panel_opacity, panel_motion_scale) =
            if panel == DesktopPanelKind::DockQuickSettings {
                let motion = aurea_desktop_api::desktop::DockFloatingPanelTransform::from_progress(
                    quick_settings_motion.progress,
                )
                .ok_or_else(|| "Quick Settings transition progress is invalid".to_owned())?;
                let logical_rect = aurea_desktop_api::desktop::DockPresentationRect {
                    x: (location.0 / scale) as f32,
                    y: (location.1 / scale) as f32,
                    width: panel_width as f32 / scale as f32,
                    height: panel_height as f32 / scale as f32,
                };
                let anchor_x = logical_rect.x + logical_rect.width / 2.0;
                let transformed = motion
                    .apply_bottom_anchored(logical_rect, anchor_x)
                    .ok_or_else(|| "Quick Settings panel transform is invalid".to_owned())?;
                (
                    (
                        (f64::from(transformed.x) * scale).round(),
                        (f64::from(transformed.y) * scale).round(),
                    ),
                    (
                        (f64::from(transformed.width) * scale).round().max(1.0) as i32,
                        (f64::from(transformed.height) * scale).round().max(1.0) as i32,
                    ),
                    motion.opacity,
                    motion.scale,
                )
            } else {
                (location, panel_size, 1.0, 1.0)
            };
        if panel == DesktopPanelKind::DockQuickSettings {
            let shadow_key = DesktopIconTextureKey {
                asset_id: "system:dock-quick-settings-shadow",
                revision: panel_key.revision ^ 0x5155_4943_4b53_4554,
                pixel_size: 352,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(shadow_key)
            {
                // Match the rounded outer edge of the Quick Settings
                // artwork at the current output size. The panel width is
                // output-relative until its 420 px cap, so its texture radius
                // must use the same resolved logical width rather than a
                // fixed reference display.
                let logical_width = f64::from(target.width()) / scale;
                let available_width = (logical_width - 32.0).max(1.0);
                let panel_logical_width = (logical_width * 0.34)
                    .clamp(1.0, 420.0)
                    .min(available_width);
                let logical_radius = aurea_human_interfaces::resolve_radius(
                    aurea_human_interfaces::RadiusRole::Panel,
                )
                .expect("canonical floating-panel radius token must resolve");
                let shadow_radius = logical_radius * 256.0 / panel_logical_width as f32 + 2.0;
                entry.insert(Some(floating_panel_shadow_snapshot(
                    256,
                    160,
                    shadow_radius,
                    shadow_radius,
                    scene.context_menu_theme(),
                )?));
            }
            let shadow_snapshot = self
                .desktop_artwork_snapshots
                .get(&shadow_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Quick Settings shadow snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, shadow_key, shadow_snapshot.clone())
                .map_err(|error| format!("Quick Settings shadow upload failed: {error}"))?;
            // The shadow's transparent padding belongs to the panel's
            // local geometry, so it must shrink and grow with the exact same
            // animated scale as the material surface.
            let padding = (48.0 * f64::from(panel_motion_scale) * scale).round();
            let shadow_padding = (96.0 * f64::from(panel_motion_scale) * scale).round() as i32;
            let shadow_size = (
                render_size.0.saturating_add(shadow_padding),
                render_size.1.saturating_add(shadow_padding),
            );
            if let Some(shadow) = self.desktop_artwork_cache.render_element_with_alpha(
                &shadow_key,
                (render_location.0 - padding, render_location.1 - padding),
                shadow_size,
                scale,
                panel_opacity,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, shadow.into());
            }
        }
        // Quick Settings now has a dedicated plate texture. Its foreground
        // snapshot contains only sharp labels and controls, so the compositor
        // can place a processed backdrop between the shadow and the content.
        if panel == DesktopPanelKind::DockQuickSettings {
            let panel_radius =
                aurea_human_interfaces::resolve_radius(aurea_human_interfaces::RadiusRole::Panel)
                    .expect("canonical floating-panel radius token must resolve");
            let backdrop_requested =
                !scene.reduced_transparency() && self.backdrop_manager.programs().is_some();
            let backdrop_processed = if backdrop_requested {
                let bounds = (
                    render_location.0 as f32,
                    render_location.1 as f32,
                    render_size.0 as f32,
                    render_size.1 as f32,
                );
                match self.backdrop_manager.process_masked(
                    renderer,
                    bounds,
                    panel_radius * scale as f32,
                ) {
                    Ok(_) => true,
                    Err(error) => {
                        eprintln!(
                            "AureaOS graphics: Quick Settings rounded Acrylic processing failed; using opaque fallback: {error}"
                        );
                        false
                    }
                }
            } else {
                false
            };
            let backdrop_available =
                backdrop_processed && self.backdrop_manager.output_target().is_some();
            let quick_surface_scale = raster_scale;
            let surface_key = DesktopIconTextureKey {
                asset_id: "system:dock-quick-settings-surface",
                revision: theme_revision
                    ^ if backdrop_available { 1_u64 << 58 } else { 0 }
                    ^ ((raster_scale as u64) << 52),
                pixel_size: 256 * raster_scale as u32,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(surface_key)
            {
                entry.insert(Some(quick_settings_surface_snapshot(
                    scene.context_menu_theme(),
                    scene.reduced_transparency(),
                    backdrop_available,
                    quick_surface_scale,
                )?));
            }
            let surface_snapshot = self
                .desktop_artwork_snapshots
                .get(&surface_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Quick Settings surface snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, surface_key, surface_snapshot.clone())
                .map_err(|error| format!("Quick Settings surface upload failed: {error}"))?;
            if backdrop_available
                && let Some(backdrop) = self.processed_backdrop_element(
                    renderer,
                    render_location,
                    render_size,
                    scale,
                    panel_opacity,
                )
            {
                elements.insert(0, backdrop.into());
            }
            if let Some(surface) = self.desktop_artwork_cache.render_element_with_alpha(
                &surface_key,
                render_location,
                render_size,
                scale,
                panel_opacity,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, surface.into());
            }
        }
        if let Some(panel_element) = self.desktop_artwork_cache.render_element_with_alpha(
            &panel_key,
            render_location,
            render_size,
            scale,
            panel_opacity,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, panel_element.into());
        }
        if panel == DesktopPanelKind::DockQuickSettings {
            self.prepare_quick_slider_icons(
                renderer,
                scene,
                render_location,
                render_size,
                panel_opacity,
                scale,
                elements,
            )?;
            self.prepare_quick_tile_icons(
                renderer,
                scene,
                render_location,
                render_size,
                panel_opacity,
                scale,
                elements,
            )?;
        }

        if panel == DesktopPanelKind::PowerConfirmation
            && let Some(request) = power_confirmation
        {
            let descriptor =
                power_confirmation_symbol_asset(request.action, scene.context_menu_theme());
            let key = descriptor.key;
            if let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
            {
                self.desktop_artwork_cache
                    .prepare(renderer, key, snapshot.clone())
                    .map_err(|error| {
                        format!("Fluent power confirmation symbol upload failed: {error}")
                    })?;
                let symbol_size = (
                    (44.0 * target.effective_scale()).round() as i32,
                    (44.0 * target.effective_scale()).round() as i32,
                );
                let symbol_location = (
                    location.0 + f64::from(panel_width) * (106.0 / 256.0),
                    location.1 + f64::from(panel_height) * (12.0 / 160.0),
                );
                if let Some(symbol) = self.desktop_artwork_cache.render_element(
                    &key,
                    symbol_location,
                    symbol_size,
                    target.effective_scale(),
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, symbol.into());
                }
            }
        }

        if panel == DesktopPanelKind::SystemSettings {
            let descriptor =
                fluent_settings_symbol_asset(scene.context_menu_theme(), target.effective_scale());
            let key = descriptor.key;
            if let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
            {
                self.desktop_artwork_cache
                    .prepare(renderer, key, snapshot.clone())
                    .map_err(|error| {
                        format!("Fluent System Settings symbol upload failed: {error}")
                    })?;
                let scale = target.effective_scale();
                let symbol_location = (
                    location.0 + f64::from(panel_width) * (24.0 / 256.0),
                    location.1 + f64::from(panel_height) * (22.0 / 160.0),
                );
                let symbol_size = ((24.0 * scale).round() as i32, (24.0 * scale).round() as i32);
                if let Some(symbol) = self.desktop_artwork_cache.render_element(
                    &key,
                    symbol_location,
                    symbol_size,
                    scale,
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, symbol.into());
                }
            }
        }

        self.prepare_window_preview_artwork(renderer, scene, target, elements)?;
        Ok(())
    }
}

/// Cheap fingerprint of the Notifications settings projection, so the panel
/// texture is rebuilt only when something it shows changed.
fn notification_settings_revision(
    page: &aurea_desktop_api::desktop_interaction::NotificationSettingsSnapshot,
) -> u64 {
    let mut hash = u64::from(page.do_not_disturb)
        | (u64::from(page.push_available) << 1)
        | (u64::from(page.push_server_rejected) << 2)
        | (u64::from(page.server_edit.is_some()) << 3);
    let mut mix = |text: &str| {
        for byte in text.bytes() {
            hash = hash.wrapping_mul(1_099_511_628_211) ^ u64::from(byte);
        }
        hash = hash.wrapping_mul(31).wrapping_add(0x9e37);
    };
    mix(&page.push_server);
    mix(page.server_edit.as_deref().unwrap_or(""));
    for entry in &page.push_apps {
        mix(&entry.app);
        mix(&entry.token);
        mix(&entry.description);
    }
    hash
}

fn quick_sliders_revision(
    sliders: aurea_desktop_api::desktop_interaction::QuickSlidersSnapshot,
) -> u64 {
    let part = |state: Option<aurea_desktop_api::desktop_interaction::QuickSliderState>| {
        state.map_or(0, |state| {
            1 | (u64::from(state.percent) << 1) | (u64::from(state.muted) << 8)
        })
    };
    part(sliders.brightness) | (part(sliders.volume) << 16)
}

fn quick_tiles_revision(tiles: aurea_desktop_api::desktop_interaction::QuickTilesSnapshot) -> u64 {
    u64::from(tiles.do_not_disturb.available)
        | (u64::from(tiles.do_not_disturb.on) << 1)
        | (u64::from(tiles.airplane_mode.available) << 2)
        | (u64::from(tiles.airplane_mode.on) << 3)
}
