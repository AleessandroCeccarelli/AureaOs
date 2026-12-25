// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Scene preparation and output rendering coordination.

use std::error::Error;

use aurea_desktop_api::input::InputDeviceProvider;

use wayland_server::Resource;

use crate::{
    frame::FrameLifecycleError,
    output::OutputId,
    render::RenderScene,
    renderer::{RenderBackend, RenderTarget},
};

use super::AureaCompositor;

/// Errors returned while rendering a compositor output.
#[derive(Debug)]
pub enum CompositorRenderError<E> {
    /// The requested output is not registered.
    UnknownOutput(OutputId),

    /// The requested output is disabled.
    OutputDisabled(OutputId),

    /// The registered output has no logical position in the output layout.
    OutputPositionUnavailable(OutputId),

    /// No frame request is waiting for this output.
    FrameNotRequested(OutputId),

    /// The supplied render target belongs to another output.
    TargetOutputMismatch {
        requested: OutputId,
        target: OutputId,
    },

    /// The frame lifecycle could not be completed.
    FrameLifecycle(FrameLifecycleError),

    /// The rendering backend failed.
    Backend(E),
}

impl<E: Error + 'static> std::fmt::Display for CompositorRenderError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownOutput(output_id) => {
                write!(formatter, "Unknown output: {output_id}")
            }
            Self::OutputDisabled(output_id) => {
                write!(formatter, "Output {output_id} is disabled")
            }
            Self::OutputPositionUnavailable(output_id) => {
                write!(
                    formatter,
                    "Output {output_id} has no logical layout position"
                )
            }
            Self::FrameNotRequested(output_id) => {
                write!(formatter, "No frame was requested for output {output_id}")
            }
            Self::TargetOutputMismatch { requested, target } => write!(
                formatter,
                "Render target belongs to output {target}, not requested output {requested}"
            ),
            Self::FrameLifecycle(error) => {
                write!(formatter, "Frame lifecycle failed: {error}")
            }
            Self::Backend(error) => {
                write!(formatter, "Rendering backend failed: {error}")
            }
        }
    }
}

impl<E: Error + 'static> Error for CompositorRenderError<E> {}

impl AureaCompositor {
    /// Schedules fresh Settings frames when the Shell edits global keyboard shortcuts.
    ///
    /// The Shell and compositor share one controller; this revision check keeps
    /// the compositor's cached panel artwork synchronized without polling the
    /// settings file or introducing a second shortcut catalogue.
    pub fn poll_keyboard_shortcuts.settings_updates(&mut self) -> bool {
        let mut changed = false;
        if self.keyboard_shortcuts.capture.is_some()
            && (self.desktop_interactions.active_panel()
                != Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
                || self.desktop_interactions.settings_section()
                    != aurea_desktop_api::desktop_interaction::SettingsSection::Keyboard
                || self.keyboard_settings.settings_tab != crate::render::KeyboardSettingsTab::Shortcuts)
        {
            self.keyboard_shortcuts.capture = None;
            changed = true;
        }
        let revision = self.keyboard_shortcuts.settings.snapshot().revision;
        if revision != self.keyboard_shortcuts.revision {
            self.keyboard_shortcuts.revision = revision;
            changed = true;
        }
        if changed {
            self.request_all_output_frames();
        }
        changed
    }

    /// Schedules output frames and invalidates menu navigation when ownership changes.
    ///
    /// Pending commands are already cleared by the shared controller when a new
    /// owner/model is published. The compositor also drops keyboard focus so a
    /// stale dropdown cannot survive an application-focus transition.
    pub fn poll_application_menu_updates(&mut self) -> bool {
        let snapshot = self.application_menus.snapshot();
        if snapshot.revision == self.application_menu_revision {
            return false;
        }
        self.application_menu_revision = snapshot.revision;
        self.application_menu_state.blur();
        self.request_all_output_frames();
        true
    }

    /// Schedules a frame whenever the Shell publishes a new consent prompt.
    pub fn poll_permission_consent_updates(&mut self) -> bool {
        let revision = self
            .desktop_interactions
            .permission_consent_controller()
            .revision();
        if revision == self.permission_consent_revision {
            return false;
        }
        self.permission_consent_revision = revision;
        self.request_all_output_frames();
        true
    }

    /// Returns whether the Launcher transition still needs animation frames.
    pub fn launcher_animation_active(&self) -> bool {
        self.dock_presentation
            .launcher_presentation(std::time::Instant::now())
            .active
    }

    /// Returns whether a Dock window-preview transition still needs frames.
    pub fn dock_preview_animation_active(&self) -> bool {
        self.dock_previews
            .presentation(std::time::Instant::now())
            .is_some_and(|presentation| presentation.active)
    }

    /// Returns whether a window snap/split preview still needs entrance frames.
    pub fn window_drag_animation_active(&self) -> bool {
        self.windowing.window_drag_preview.is_some_and(|preview| {
            preview.animation_active(
                std::time::Instant::now(),
                self.dock_presentation.reduced_motion(),
            )
        })
    }

    /// Returns whether any managed window lifecycle transition needs another frame.
    pub fn window_lifecycle_animation_active(&self) -> bool {
        self.windowing.window_manager
            .window_transitions_active(std::time::Instant::now())
    }

    /// Returns whether the Dock transition still needs animation frames.
    pub fn dock_animation_active(&self) -> bool {
        let now = std::time::Instant::now();
        self.dock_presentation.dock_presentation(now).active
            || self
                .dock_presentation
                .quick_settings_presentation(now)
                .active
    }

    /// Polls the asynchronous wallpaper decoder and schedules a frame when its
    /// pixels become available. This keeps worker completion independent from
    /// unrelated input or client damage events.
    pub fn poll_wallpaper_decode(&mut self) -> bool {
        let selected = self.desktop_manager.wallpaper_manager().selected();
        let became_ready = {
            let mut runtime = self
                .wallpaper_runtime
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let was_ready = runtime.pixels().is_some();
            runtime.refresh(selected).is_some() && !was_ready
        };

        if became_ready {
            self.request_all_output_frames();
        }

        became_ready
    }

    /// Returns whether the selected wallpaper still needs asynchronous CPU decoding.
    pub fn wallpaper_decode_pending(&self) -> bool {
        self.desktop_manager
            .wallpaper_manager()
            .selected()
            .is_some()
            && self
                .wallpaper_runtime
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .decode_pending()
    }

    /// Builds a snapshot of the currently mapped surfaces and pointer image.
    pub fn render_scene(&self) -> RenderScene<'_> {
        let focused_window = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus());
        let dock_snapshot = self
            .window_manager
            .dock_window_snapshots(focused_window.as_ref());
        self.dock_windows.publish(dock_snapshot);
        let pointer_location = self
            .pointer_position
            .current()
            .map(|position| smithay::utils::Point::from(position.coordinates()));
        let context_menu = self
            .desktop_interactions
            .context_menu_position()
            .and_then(|anchor| self.context_menu_layout(anchor));
        let mut keyboard_layout_settings = self.keyboard_settings.layout_settings_snapshot().clone();
        if let Some(query) = self
            .desktop_interactions
            .settings_text_field_controller()
            .text_of(aurea_desktop_api::desktop_interaction::SettingsField::KeyboardLayoutSearch)
        {
            keyboard_layout_settings.search_query = query;
        }
        let active_locale_tag = self
            .desktop_interactions
            .active_locale_controller()
            .snapshot();
        let application_menu_bar = self.application_menus.snapshot().request.map(|request| {
            aurea_human_interfaces::application_menu::ApplicationMenuBarPresentation::new(
                request.menu_bar(),
                aurea_human_interfaces::localization::Locale::from_language_tag(&active_locale_tag),
            )
        });
        // AureaOS window policy is the source of truth for the output
        // scene. Resolve protocol handles only after native filtering and
        // ordering, at this adapter boundary.
        let legacy_visible_ids = self
            .windowing
            .window_manager()
            .visible_toplevels_with_location()
            .filter_map(|(toplevel, _)| {
                self.window_protocols.id_for_surface(toplevel.wl_surface())
            })
            .collect::<std::collections::BTreeSet<_>>();

        let native_render_targets = self
            .windowing
            .native
            .snapshot()
            .into_iter()
            // Workspace and tab visibility remain on the transitional policy
            // path until their state is migrated. Native snapshots still own
            // stacking order and committed geometry for the selected windows.
            .filter(|window| legacy_visible_ids.contains(&window.id))
            .filter_map(|window| {
                let surface = self.window_protocols.surface(window.id)?;
                let toplevel = self
                    .windowing
                    .window_manager()
                    .toplevel_for_surface(surface)?;
                let dock_window_id = self
                    .windowing
                    .window_manager()
                    .dock_window_id_for_surface(surface)?;
                Some(crate::render::NativeWindowRenderTarget {
                    surface: toplevel,
                    window_id: dock_window_id,
                    geometry: window.geometry,
                    maximized: self
                        .windowing
                        .window_manager()
                        .is_toplevel_maximized(surface),
                })
            })
            .collect::<Vec<_>>();

        RenderScene::from_native_windowing(
            &self.windowing.window_manager,
            &native_render_targets,
        )
            // Capture keyboard focus from the complete desktop scene before
            // Peek filters the rendered toplevel list to one preview target.
            .with_keyboard_focus(focused_window.as_ref())
            .with_dock_peek(
                pointer_location.and_then(|location| self.dock_preview_window_at(location)),
            )
            .with_window_style({
                use aurea_desktop_api::{
                    appearance::{ColorScheme, MotionRole},
                    backdrop::{BackdropBlur, BackdropPolicy, BackdropSaturation},
                    window_style::{WindowElevation, WindowShadowStyle},
                };
                use aurea_human_interfaces::{
                    ElevationRole, MaterialRole, RadiusRole, resolve_material, resolve_motion,
                    resolve_radius, resolve_shadow,
                };

                let mut style = aurea_desktop_api::window_style::WindowStyleSnapshot::default();
                let scheme = match self.desktop_manager.theme() {
                    crate::desktop::DesktopTheme::Light => ColorScheme::Light,
                    crate::desktop::DesktopTheme::Dark => ColorScheme::Dark,
                };
                style.appearance.color_scheme = scheme;

                // Human Interfaces owns the actual theme values. The compositor
                // only adapts the resolved semantic recipes to its render contract.
                if let Some(radius) = resolve_radius(RadiusRole::Window) {
                    style.surface.corner_radius = radius;
                }
                if let Some(material) = resolve_material(MaterialRole::WindowMica, scheme) {
                    // Material values enter the dedicated backdrop contract.
                    style.backdrop.enabled = material.backdrop_blur_px.unwrap_or(0.0) > 0.0;
                    style.backdrop.blur = BackdropBlur {
                        radius_px: material.backdrop_blur_px.unwrap_or(0.0).clamp(0.0, 48.0),
                        ..BackdropBlur::default()
                    };
                    style.backdrop.saturation = BackdropSaturation {
                        percent: material
                            .saturation_percent
                            .unwrap_or(100.0)
                            .clamp(50.0, 200.0),
                    };
                    if let Some(shadow) = material.shadow {
                        style.surface.shadow = WindowShadowStyle {
                            elevation: WindowElevation::Window,
                            blur_radius: shadow.blur_radius,
                            offset_y: shadow.offset_y,
                            opacity: 1.0,
                        };
                    }
                }
                if let Some(shadow) = resolve_shadow(ElevationRole::Soft, scheme) {
                    style.floating_shadow = WindowShadowStyle {
                        elevation: WindowElevation::Floating,
                        blur_radius: shadow.blur_radius,
                        offset_y: shadow.offset_y,
                        opacity: 1.0,
                    };
                }
                if let Some(shadow) = resolve_shadow(ElevationRole::Strong, scheme) {
                    style.dialog_shadow = WindowShadowStyle {
                        elevation: WindowElevation::Dialog,
                        blur_radius: shadow.blur_radius,
                        offset_y: shadow.offset_y,
                        opacity: f32::from(shadow.color.alpha) / 255.0,
                    };
                }

                style.backdrop = BackdropPolicy {
                    reduced_transparency: style.appearance.reduced_transparency,
                    ..BackdropPolicy::default()
                }
                .resolve(style.backdrop);

                let reduced_motion = style.appearance.reduced_motion;
                if let Some(motion) = resolve_motion(MotionRole::Hover, scheme, reduced_motion) {
                    style.motion.hover = motion;
                }
                if let Some(motion) = resolve_motion(MotionRole::Standard, scheme, reduced_motion) {
                    style.motion.standard = motion;
                }
                if let Some(motion) = resolve_motion(MotionRole::Entrance, scheme, reduced_motion) {
                    style.motion.entrance = motion;
                }
                if let Some(motion) = resolve_motion(MotionRole::Exit, scheme, reduced_motion) {
                    style.motion.exit = motion;
                }
                style
            })
            .with_dock_previews(self.dock_previews.presentation(std::time::Instant::now()))
            .with_dock_system_status(self.dock_system_status.snapshot().1)
            .with_dock_favorites(self.dock_favorites.snapshot().1)
            .with_applications(self.applications.snapshot())
            .with_dock_windows(self.dock_windows.snapshot())
            .with_snap_groups(
                self.windowing.window_manager
                    .active_snap_groups()
                    .flat_map(|group| {
                        group.members().iter().map(|(surface, _)| {
                            use std::hash::{Hash, Hasher};
                            let mut identity = std::collections::hash_map::DefaultHasher::new();
                            surface.id().hash(&mut identity);
                            (format!("{:016x}", identity.finish()), group.member_count())
                        })
                    })
                    .collect(),
            )
            .with_reduced_motion(self.dock_presentation.reduced_motion())
            .with_reduced_transparency(self.dock_presentation.reduced_transparency())
            .with_active_panel(self.desktop_interactions.active_panel())
            .with_settings_section(self.desktop_interactions.settings_section())
            .with_pointing_settings_tab(self.pointing.pointing_settings_tab)
            .with_keyboard_settings_tab(self.keyboard_settings.settings_tab)
            .with_keyboard_layout_settings(keyboard_layout_settings)
            .with_keyboard_shortcuts.settings(self.keyboard_shortcuts.settings.snapshot())
            .with_keyboard_shortcuts.capture_id(
                self.keyboard_shortcuts.capture
                    .as_ref()
                    .map(|id| id.as_str().to_owned()),
            )
            .with_pointing_devices(self.pointing_devices().devices())
            .with_touchscreen_all_output_choices({
                let mut outputs = self
                    .output_manager
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .map(|output| (output.id(), output.name().to_owned()))
                    .collect::<Vec<_>>();
                outputs.sort_by_key(|(output_id, _)| *output_id);
                outputs
            })
            .with_touchscreen_output_choices({
                let mut choices = self
                    .output_manager
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .map(|output| (output.id(), output.name().to_owned()))
                    .collect::<Vec<_>>();
                choices.sort_by_key(|(output_id, _)| *output_id);
                let page_count = choices.len().div_ceil(4).max(1);
                let page = self.pointing.touchscreen_output_page.min(page_count - 1);
                let start = page * 4;
                choices.into_iter().skip(start).take(4).collect()
            })
            .with_touchscreen_output_page(
                self.pointing.touchscreen_output_page.min(
                    self.display.output_manager
                        .registry()
                        .iter()
                        .filter(|output| output.is_enabled())
                        .count()
                        .div_ceil(4)
                        .max(1)
                        - 1,
                ),
                self.display.output_manager
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .count()
                    .div_ceil(4)
                    .max(1),
            )
            .with_touchscreen_output_assignments(
                self.pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|device| {
                        device.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
                    })
                    .map(|device| {
                        let (assigned, unavailable) =
                            self.touchscreen_outputs.assignment_status(device.id);
                        let resolved = self.touchscreen_output(device.id).or(assigned);
                        (device.id, resolved, unavailable)
                    })
                    .collect(),
            )
            .with_touchscreen_calibrations(
                self.pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|device| {
                        device.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
                    })
                    .filter_map(|device| {
                        let progress = self.touchscreen_calibration_progress(device.id).ok()?;
                        let target = self
                            .touchscreen_calibration_target(device.id)
                            .ok()
                            .flatten();
                        let candidate_ready = self
                            .preview_touchscreen_calibration(device.id)
                            .ok()
                            .flatten()
                            .is_some();
                        Some((device.id, progress, target, candidate_ready))
                    })
                    .collect(),
            )
            .with_touchscreen_calibration_output_origins(
                self.pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|device| {
                        device.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
                    })
                    .filter(|device| self.touchscreen_calibration_progress(device.id).is_ok())
                    .filter_map(|device| {
                        let output = self.touchscreen_output(device.id)?;
                        let bounds = self.display.output_manager.logical_bounds(output).ok()??;
                        let origin = bounds.origin();
                        Some((
                            device.id,
                            i32::try_from(origin.x).ok()?,
                            i32::try_from(origin.y).ok()?,
                            self.display.output_manager.registry().get(output)?.transform(),
                        ))
                    })
                    .collect(),
            )
            .with_pointer_settings(
                self.pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|device| {
                        device.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                    })
                    .map(|device| (device.id, self.pointing.pointer_settings_for(device.id)))
                    .collect(),
            )
            .with_observed_pointer_buttons(
                self.pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|device| {
                        device.kind == aurea_desktop_api::input::InputDeviceKind::Mouse
                    })
                    .map(|device| {
                        (
                            device.id,
                            self.observed_pointer_auxiliary_buttons(device.id)
                                .into_iter()
                                .map(|code| {
                                    (code, self.pointer_button_mapping_action(device.id, code))
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            )
            .with_touchpad_gesture_profiles(
                self.pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|device| {
                        device.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                    })
                    .filter_map(|device| {
                        self.touchpad_gesture_profile(device.id)
                            .map(|profile| (device.id, profile))
                    })
                    .collect(),
            )
            .with_touchpad_settings(
                self.pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|device| {
                        device.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad
                    })
                    .map(|device| (device.id, self.touchpad_settings_for(device.id)))
                    .collect(),
            )
            .with_pen_settings(
                self.pointing_devices()
                    .devices()
                    .into_iter()
                    .filter(|device| {
                        device.kind == aurea_desktop_api::input::InputDeviceKind::Tablet
                    })
                    .filter_map(|device| {
                        self.pointer_manager.pen_settings(device.id)
                            .map(|settings| (device.id, settings))
                    })
                    .collect(),
            )
            .with_bluetooth_settings(
                self.desktop_interactions
                    .bluetooth_settings_controller()
                    .snapshot(),
            )
            .with_secret_input(
                self.desktop_interactions
                    .secret_input_controller()
                    .snapshot(),
            )
            .with_snap_layout_selected_index(self.windowing.snap_layout_selected_index)
            .with_emoji_picker_query(
                self.desktop_interactions
                    .emoji_picker_search_controller()
                    .query(),
            )
            .with_emoji_picker_category(
                self.desktop_interactions
                    .emoji_picker_search_controller()
                    .category()
                    .to_owned(),
            )
            .with_emoji_picker_recents(
                self.desktop_interactions
                    .emoji_picker_recents_controller()
                    .snapshot(),
            )
            .with_emoji_picker_selected_index(
                self.desktop_interactions
                    .emoji_picker_search_controller()
                    .selected_index(),
            )
            .with_emoji_picker_selected_variant_index(
                self.desktop_interactions
                    .emoji_picker_search_controller()
                    .selected_variant_index(),
            )
            .with_emoji_picker_input_availability(
                self.desktop_interactions
                    .input_method_availability_controller()
                    .snapshot(),
            )
            .with_window_management(
                self.windowing.tiling_settings.window_management().snapshot(),
                self.windowing.window_manager.active_workspace(),
            )
            .with_locale_tag(
                &self
                    .desktop_interactions
                    .active_locale_controller()
                    .snapshot(),
            )
            .with_power_confirmation(self.desktop_interactions.power_confirmation())
            .with_permission_consent(self.desktop_interactions.permission_consent())
            .with_application_menu_bar(application_menu_bar)
            .with_context_menu(context_menu, self.desktop_manager.theme())
            .with_desktop({
                let desktop = self.desktop_manager.snapshot();
                // Decode work is polled centrally by the event loop before
                // pending outputs are rendered. A scene snapshot must only
                // borrow the completed CPU image: polling here would repeat
                // worker synchronization once per output/frame.
                let pixels = self
                    .wallpaper_runtime
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .pixels();
                desktop.with_wallpaper_pixels(pixels)
            })
            .with_desktop_items(
                crate::desktop::DesktopItemsSnapshot::capture(self.desktop_items())
                    .with_selected_item(self.desktop_selection.selected_item()),
            )
            .with_workspace_osd(
                self.workspace_osd_active()
                    .then_some((self.windowing.window_manager.active_workspace() + 1) as u8),
            )
            .with_workspace_transition(self.workspace_transition_progress())
            .with_drag_preview(self.windowing.window_drag_preview)
            .with_snap_assist(
                self.windowing.snap_assist
                    .as_ref()
                    .and_then(super::snap_assist::SnapAssistSession::presentation),
            )
            .with_cursor(
                &self.cursor_image,
                pointer_location,
                self.cursor_locate_scale(),
            )
            .with_cursor_trail(self.pointing.cursor_trail.visible_at(std::time::Instant::now()))
    }

    /// Renders a previously requested frame on an enabled output.
    ///
    /// A frame request must be queued before calling this method.
    /// The frame lifecycle is completed even when the backend returns an error.
    ///
    /// The backend owns graphics-API details and is responsible for
    /// presenting the completed frame.
    pub fn render_output<B: RenderBackend>(
        &mut self,
        backend: &mut B,
        output_id: OutputId,
    ) -> Result<(), CompositorRenderError<B::Error>> {
        let output = self
            .output_manager
            .registry()
            .get(output_id)
            .ok_or(CompositorRenderError::UnknownOutput(output_id))?;

        if !output.is_enabled() {
            return Err(CompositorRenderError::OutputDisabled(output_id));
        }

        let position = self
            .output_manager
            .layout()
            .get(output_id)
            .ok_or(CompositorRenderError::OutputPositionUnavailable(output_id))?;
        let target = RenderTarget::from_output(output, (position.x(), position.y()))
            .ok_or(CompositorRenderError::OutputDisabled(output_id))?;

        self.render_output_with_target(backend, output_id, target)
    }

    /// Renders a requested frame using an explicitly prepared target.
    ///
    /// A KMS transaction can build this target from a detached candidate
    /// OutputManager, stage its native mode, and render at candidate dimensions
    /// without publishing the candidate to Wayland before presentation.
    /// The output must already be enabled in the live manager and have a
    /// scheduled frame; this method never changes logical output state.
    pub fn render_output_with_target<B: RenderBackend>(
        &mut self,
        backend: &mut B,
        output_id: OutputId,
        target: RenderTarget,
    ) -> Result<(), CompositorRenderError<B::Error>> {
        let output = self
            .output_manager
            .registry()
            .get(output_id)
            .ok_or(CompositorRenderError::UnknownOutput(output_id))?;
        if !output.is_enabled() {
            return Err(CompositorRenderError::OutputDisabled(output_id));
        }
        if target.output_id() != output_id {
            return Err(CompositorRenderError::TargetOutputMismatch {
                requested: output_id,
                target: target.output_id(),
            });
        }

        let token = self
            .begin_output_frame(output_id)
            .ok_or(CompositorRenderError::FrameNotRequested(output_id))?;
        let render_result = {
            let scale = target.effective_scale() as f32;
            let output_size = (
                target.width() as f32 / scale,
                target.height() as f32 / scale,
            );
            let dock_style = self.dock_presentation.style();
            let now = std::time::Instant::now();
            match dock_style.mode {
                aurea_desktop_api::desktop::DockPresentationMode::AlwaysVisible => {
                    self.dock_presentation.set_dock_visible(true);
                }
                aurea_desktop_api::desktop::DockPresentationMode::Intelligent => {
                    let fullscreen = self.windowing.window_manager.active_window_is_fullscreen();
                    let pointer_at_bottom_edge = self
                        .pointer_position
                        .current()
                        .map(|position| position.coordinates())
                        .zip(self.display.output_manager.logical_bounds(output_id).ok().flatten())
                        .is_some_and(|((pointer_x, pointer_y), bounds)| {
                            let origin = bounds.origin();
                            let size = bounds.size();
                            let left = origin.x as f64;
                            let right = left + f64::from(size.width);
                            let bottom = origin.y as f64 + f64::from(size.height);
                            pointer_x >= left
                                && pointer_x < right
                                && pointer_y >= bottom - 2.0
                                && pointer_y <= bottom
                        });
                    self.dock_presentation
                        .set_dock_visible(!fullscreen || pointer_at_bottom_edge);
                }
                aurea_desktop_api::desktop::DockPresentationMode::AutoHide => {}
            }
            let quick_settings_open = self.desktop_interactions.active_panel()
                == Some(
                    aurea_desktop_api::desktop_interaction::DesktopPanelKind::DockQuickSettings,
                );
            self.dock_presentation
                .set_quick_settings_open(quick_settings_open);
            let quick_settings_motion = self.dock_presentation.quick_settings_presentation(now);
            let dock_motion = self.dock_presentation.dock_presentation(now);
            let dock = dock_style.presentation(output_size, dock_motion.visible);
            let scene = self
                .render_scene()
                .with_dock(dock)
                .with_dock_motion(dock_motion)
                .with_dock_running_apps_scroll_offset(
                    self.dock_presentation.running_apps_scroll_offset(),
                )
                .with_launcher_presentation(self.dock_presentation.launcher_presentation(now))
                .with_clipboard_history_enabled(
                    self.desktop_interactions
                        .clipboard_history_panel_controller()
                        .snapshot()
                        .enabled,
                )
                .with_clipboard_flyout({
                    let panel = self
                        .desktop_interactions
                        .clipboard_history_panel_controller();
                    // The flyout never outlives the Launcher it is attached to.
                    panel.sync_launcher_visibility(
                        self.dock_presentation.launcher_presentation(now).visible,
                    );
                    panel.is_open().then(|| panel.snapshot())
                })
                .with_notification_toasts(
                    self.desktop_interactions
                        .notification_toast_controller()
                        .snapshot(),
                )
                .with_system_osd(self.desktop_interactions.osd_controller().snapshot())
                .with_keyboard_identification(self.keyboard_settings.identification.clone())
                .with_notification_center(
                    self.desktop_interactions
                        .notification_center_controller()
                        .snapshot(),
                )
                .with_quick_tiles(
                    self.desktop_interactions
                        .quick_tiles_controller()
                        .snapshot(),
                )
                .with_quick_sliders(
                    self.desktop_interactions
                        .quick_sliders_controller()
                        .snapshot(),
                )
                .with_notification_settings(self.notification_settings_view())
                .with_dock_quick_settings_presentation(quick_settings_motion);
            backend.render_frame(&target, &scene)
        };
        self.complete_output_frame(token)
            .map_err(CompositorRenderError::FrameLifecycle)?;
        if render_result.is_ok() && backend.frame_queued() {
            self.capture_frame_callbacks(output_id);
        }
        render_result.map_err(CompositorRenderError::Backend)
    }
}
