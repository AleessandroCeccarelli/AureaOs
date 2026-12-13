// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Collects mapped surfaces into a renderable scene.

pub mod cursor;
pub mod dmabuf_layout;
pub mod geometry;
pub mod shm_buffer;
pub mod shm_surface;
pub mod surface_composition;
pub mod surface_tree;
pub mod text;

use surface_tree::SurfaceTreeSnapshot;
use aurea_desktop_api::window_style::WindowTransitionFrame;

use aurea_desktop_api::{
    desktop::{
        DesktopContextMenuLayout, DockMotionPresentation, DockPresentation, LauncherPresentation,
    },
    desktop_interaction::{
        DesktopPanelKind, InputMethodAvailability, PowerConfirmationPresentation,
    },
};

use crate::desktop::{DesktopItemsSnapshot, DesktopSnapshot, DesktopTheme};

use smithay::{
    desktop::Window,
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::{IsAlive, Logical, Point},
    wayland::{
        compositor::with_states,
        shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData},
    },
};

use aurea_human_interfaces::localization::{Locale, SettingsText};

use crate::{input::cursor_trail::CursorTrailSample, window_manager::WindowManager};

type CursorSurfacePresentation = (WlSurface, Point<i32, Logical>, Point<i32, Logical>);

/// Immutable desktop, context-menu, mapped-surface and pointer state for one rendering pass.
pub struct RenderScene<'a> {
    desktop: DesktopSnapshot,
    desktop_items: DesktopItemsSnapshot,
    dock: Option<DockPresentation>,
    dock_previews: Option<aurea_desktop_api::desktop::DockPreviewSnapshot>,
    dock_motion: DockMotionPresentation,
    launcher: LauncherPresentation,
    context_menu: Option<DesktopContextMenuLayout>,
    active_panel: Option<DesktopPanelKind>,
    snap_layout_selected_index: usize,
    emoji_picker_query: String,
    emoji_picker_category: String,
    emoji_picker_recents: Vec<String>,
    emoji_picker_selected_index: usize,
    emoji_picker_selected_variant_index: usize,
    emoji_picker_input_availability: InputMethodAvailability,
    power_confirmation: Option<PowerConfirmationPresentation>,
    workspace_osd: Option<u8>,
    workspace_transition: Option<(f64, i8)>,
    drag_preview: Option<crate::tiling::drag::DragPreview>,
    reduced_motion: bool,
    reduced_transparency: bool,
    snap_assist: Option<SnapAssistPresentation>,
    context_menu_theme: DesktopTheme,
    window_management: aurea_desktop_api::window_management::WindowManagementPreferences,
    active_workspace: usize,
    locale: Locale,
    toplevels: Vec<RenderToplevel<'a>>,
    keyboard_focus: Option<WindowFocusPresentation>,
    window_style: aurea_desktop_api::window_style::WindowStyleSnapshot,
    tab_groups: Vec<TabGroupPresentation>,
    snap_group_members: Vec<(String, usize)>,
    window_chrome: Vec<WindowChromePresentation>,
    cursor_surface: Option<CursorSurfacePresentation>,
    native_cursor_location: Option<Point<i32, Logical>>,
    native_cursor_pointer_location: Option<Point<f64, Logical>>,
    native_cursor_asset: Option<&'static str>,
    native_cursor_scale: f64,
    cursor_trail: Vec<CursorTrailSample>,
}

struct RenderToplevel<'a> {
    surface: &'a ToplevelSurface,
    location: Point<i32, Logical>,
    dock_window_id: u64,
    transition: Option<WindowTransitionFrame>,
}

/// Immutable bounds of the one toplevel that owns keyboard focus.
#[derive(Clone, Copy, Debug)]
pub struct WindowFocusPresentation {
    pub location: Point<i32, Logical>,
    pub size: smithay::utils::Size<i32, Logical>,
}

/// Immutable geometry for a compositor-owned tab strip.
#[derive(Clone, Copy, Debug)]
pub struct TabGroupPresentation {
    pub id: u64,
    pub location: Point<i32, Logical>,
    pub size: smithay::utils::Size<i32, Logical>,
    pub member_count: usize,
    pub active_index: usize,
}

/// Immutable geometry for the post-snap candidate and zone chooser.
#[derive(Clone, Debug)]
pub struct SnapAssistPresentation {
    pub output: crate::tiling::TileRect,
    pub zones: Vec<crate::tiling::TileRect>,
    pub selected_zone: crate::tiling::TileRect,
    pub candidate_bounds: Vec<crate::tiling::TileRect>,
    pub candidate_ids: Vec<String>,
    pub candidate_titles: Vec<String>,
    pub selected_candidate_index: usize,
    /// Interpolated focus-card bounds during the short selection transition.
    pub animated_focus_bounds: Option<crate::tiling::TileRect>,
}

/// Output-independent geometry for one compositor-owned window caption.
#[derive(Clone, Debug)]
pub struct WindowChromePresentation {
    pub surface_id: String,
    pub location: Point<i32, Logical>,
    pub size: smithay::utils::Size<i32, Logical>,
    pub title: String,
    pub maximized: bool,
    pub hovered_control: Option<aurea_desktop_api::window_chrome::WindowCaptionAction>,
}

/// One renderable Wayland surface buffer, preserving the scene's stacking order.
#[cfg(feature = "drm")]
pub enum OrderedSurfaceBufferSnapshot {
    /// CPU-readable shared-memory content uploaded by the compositor.
    Shm(SurfaceTreeSnapshot),
    /// Client DMA-BUF content requiring device import and producer synchronization.
    Dmabuf(surface_tree::SurfaceTreeDmabufSnapshot),
}

fn stable_surface_id(surface: &WlSurface) -> String {
    use std::hash::{Hash, Hasher};
    let mut identity = std::collections::hash_map::DefaultHasher::new();
    surface.id().hash(&mut identity);
    format!("{:016x}", identity.finish())
}

impl<'a> RenderScene<'a> {
    /// Attaches the current Shell-owned grouped Dock preview request.
    pub fn with_dock_previews(
        mut self,
        previews: Option<aurea_desktop_api::desktop::DockPreviewSnapshot>,
    ) -> Self {
        self.dock_previews = previews;
        self
    }

    /// Returns the grouped Dock preview requested by the Shell, if any.
    pub fn dock_previews(&self) -> Option<&aurea_desktop_api::desktop::DockPreviewSnapshot> {
        self.dock_previews.as_ref()
    }

    /// Builds a scene from the window manager's currently mapped toplevels.
    pub fn from_window_manager(window_manager: &'a WindowManager) -> Self {
        let transition_now = std::time::Instant::now();
        Self {
            desktop: DesktopSnapshot::new(
                crate::desktop::DesktopSurface::new(
                    crate::desktop::DesktopTheme::Light.desktop_color(),
                ),
                None,
            ),
            desktop_items: DesktopItemsSnapshot::default(),
            dock: None,
            dock_previews: None,
            dock_motion: DockMotionPresentation {
                progress: 1.0,
                offset_y: 0.0,
                active: false,
                visible: true,
            },
            launcher: LauncherPresentation {
                progress: 0.0,
                visible: false,
                active: false,
            },
            context_menu: None,
            active_panel: None,
            snap_layout_selected_index: 0,
            emoji_picker_query: String::new(),
            emoji_picker_category: "all".to_owned(),
            emoji_picker_recents: Vec::new(),
            emoji_picker_selected_index: 0,
            emoji_picker_selected_variant_index: 0,
            emoji_picker_input_availability: InputMethodAvailability::Unavailable,
            power_confirmation: None,
            workspace_osd: None,
            workspace_transition: None,
            drag_preview: None,
            reduced_motion: false,
            reduced_transparency: false,
            snap_assist: None,
            context_menu_theme: DesktopTheme::Light,
            window_management:
                aurea_desktop_api::window_management::WindowManagementPreferences::default(),
            active_workspace: 0,
            locale: Locale::default(),
            toplevels: window_manager
                .visible_toplevels_with_dock_id_location()
                .map(|(surface, location, dock_window_id)| RenderToplevel {
                    surface,
                    location,
                    dock_window_id,
                    transition: window_manager.window_transition_frame(surface.wl_surface(), transition_now),
                })
                .collect(),
            keyboard_focus: None,
            window_style: aurea_desktop_api::window_style::WindowStyleSnapshot::default(),
            window_chrome: window_manager
                .visible_toplevels_with_location()
                .filter_map(|(surface, location)| {
                    let size = Window::new_wayland_window(surface.clone()).geometry().size;
                    (size.w > 0 && size.h > 0).then(|| {
                        let title = with_states(surface.wl_surface(), |states| {
                            states
                                .data_map
                                .get::<XdgToplevelSurfaceData>()
                                .and_then(|data| {
                                    data.lock()
                                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                                        .title
                                        .clone()
                                })
                        })
                        .unwrap_or_default();
                        WindowChromePresentation {
                            surface_id: stable_surface_id(surface.wl_surface()),
                            location,
                            size,
                            title,
                            maximized: window_manager.is_toplevel_maximized(surface.wl_surface()),
                            hovered_control: None,
                        }
                    })
                })
                .collect(),
            snap_group_members: Vec::new(),
            tab_groups: window_manager
                .active_tab_group_layouts()
                .into_iter()
                .map(
                    |(id, location, size, member_count, active_index)| TabGroupPresentation {
                        id,
                        location,
                        size,
                        member_count,
                        active_index,
                    },
                )
                .collect(),
            cursor_surface: None,
            native_cursor_location: None,
            native_cursor_pointer_location: None,
            native_cursor_asset: None,
            native_cursor_scale: 1.0,
            cursor_trail: Vec::new(),
        }
    }

    /// Captures the keyboard focus independently from pointer hover and Dock peek state.
    pub fn with_keyboard_focus(mut self, focused_surface: Option<&WlSurface>) -> Self {
        self.keyboard_focus = focused_surface.and_then(|focused| {
            self.toplevels.iter().find_map(|toplevel| {
                if toplevel.surface.wl_surface() != focused {
                    return None;
                }
                let size = Window::new_wayland_window(toplevel.surface.clone())
                    .geometry()
                    .size;
                (size.w > 0 && size.h > 0).then_some(WindowFocusPresentation {
                    location: toplevel.location,
                    size,
                })
            })
        });
        self
    }

    /// Captures the canonical shared window style for this render frame.
    pub fn with_window_style(
        mut self,
        style: aurea_desktop_api::window_style::WindowStyleSnapshot,
    ) -> Self {
        self.window_style = style;
        self
    }

    /// Returns the canonical window behavior and appearance contract.
    pub fn window_style(&self) -> aurea_desktop_api::window_style::WindowStyleSnapshot {
        self.window_style
    }

    /// Returns bounds for the sole keyboard-focused toplevel, if it is on this workspace.
    pub fn keyboard_focus(&self) -> Option<WindowFocusPresentation> {
        self.keyboard_focus
    }

    /// Replaces the desktop state captured for this render frame.
    pub fn with_desktop(mut self, desktop: DesktopSnapshot) -> Self {
        self.desktop = desktop;
        self
    }

    /// Returns the immutable desktop state captured for this frame.
    pub fn desktop(&self) -> &DesktopSnapshot {
        &self.desktop
    }

    /// Replaces the desktop-entry collection captured for this render frame.
    pub fn with_desktop_items(mut self, items: DesktopItemsSnapshot) -> Self {
        self.desktop_items = items;
        self
    }

    /// Returns the owned desktop-entry snapshot captured for this frame.
    pub fn desktop_items(&self) -> &DesktopItemsSnapshot {
        &self.desktop_items
    }

    /// Adds the immutable Dock presentation captured for this render frame.
    pub fn with_dock(mut self, dock: Option<DockPresentation>) -> Self {
        self.dock = dock;
        self
    }

    /// Returns the Dock presentation captured for this render frame.
    pub fn dock(&self) -> Option<DockPresentation> {
        self.dock
    }

    /// Adds the sampled Dock motion state captured for this frame.
    pub fn with_dock_motion(mut self, motion: DockMotionPresentation) -> Self {
        self.dock_motion = motion;
        self
    }

    /// Returns the sampled Dock motion state for this frame.
    pub fn dock_motion(&self) -> DockMotionPresentation {
        self.dock_motion
    }

    /// Adds the sampled Launcher transition state captured for this frame.
    pub fn with_launcher_presentation(mut self, presentation: LauncherPresentation) -> Self {
        self.launcher = presentation;
        self
    }

    /// Returns the Launcher transition state for this frame.
    pub fn launcher_presentation(&self) -> LauncherPresentation {
        self.launcher
    }

    /// Returns whether Launcher artwork should be included in this frame.
    pub fn launcher_open(&self) -> bool {
        self.launcher.visible
    }

    /// Adds the compositor-owned desktop context-menu geometry for this frame.
    pub fn with_context_menu(
        mut self,
        menu: Option<DesktopContextMenuLayout>,
        theme: DesktopTheme,
    ) -> Self {
        self.context_menu = menu;
        self.context_menu_theme = theme;
        self
    }

    /// Adds the active semantic desktop panel to this immutable frame snapshot.
    pub fn with_active_panel(mut self, panel: Option<DesktopPanelKind>) -> Self {
        self.active_panel = panel;
        self
    }

    /// Captures the keyboard-focused Snap Layout card for this render frame.
    pub fn with_snap_layout_selected_index(mut self, index: usize) -> Self {
        self.snap_layout_selected_index = index.min(5);
        self
    }

    /// Returns the focused Snap Layout card index.
    pub fn snap_layout_selected_index(&self) -> usize {
        self.snap_layout_selected_index
    }

    /// Captures the current Emoji Picker search query for this render frame.
    pub fn with_emoji_picker_query(mut self, query: String) -> Self {
        self.emoji_picker_query = query.chars().take(64).collect();
        self
    }

    /// Captures the active Emoji Picker category for this render frame.
    pub fn with_emoji_picker_category(mut self, category: String) -> Self {
        self.emoji_picker_category = category;
        self
    }

    /// Captures whether the focused application can receive inserted text.
    pub fn with_emoji_picker_input_availability(
        mut self,
        availability: InputMethodAvailability,
    ) -> Self {
        self.emoji_picker_input_availability = availability;
        self
    }

    /// Returns input-method availability for this frame.
    pub fn emoji_picker_input_availability(&self) -> InputMethodAvailability {
        self.emoji_picker_input_availability
    }

    /// Returns the active category id.
    pub fn emoji_picker_category(&self) -> &str {
        &self.emoji_picker_category
    }

    /// Captures the recent emoji list for this render frame.
    pub fn with_emoji_picker_recents(mut self, entries: Vec<String>) -> Self {
        self.emoji_picker_recents = entries.into_iter().take(12).collect();
        self
    }

    /// Returns recent emoji in most-recently-used order.
    pub fn emoji_picker_recents(&self) -> &[String] {
        &self.emoji_picker_recents
    }

    /// Captures the keyboard-highlighted result for this render frame.
    pub fn with_emoji_picker_selected_index(mut self, index: usize) -> Self {
        self.emoji_picker_selected_index = index;
        self
    }

    /// Returns the highlighted result index captured for this frame.
    pub fn emoji_picker_selected_index(&self) -> usize {
        self.emoji_picker_selected_index
    }

    /// Captures the highlighted Unicode variant for this render frame.
    pub fn with_emoji_picker_selected_variant_index(mut self, index: usize) -> Self {
        self.emoji_picker_selected_variant_index = index;
        self
    }

    /// Returns the highlighted variant index captured for this frame.
    pub fn emoji_picker_selected_variant_index(&self) -> usize {
        self.emoji_picker_selected_variant_index
    }

    /// Returns the search query captured for this render frame.
    pub fn emoji_picker_query(&self) -> &str {
        &self.emoji_picker_query
    }

    /// Returns the active semantic panel captured for this frame, if any.
    pub fn active_panel(&self) -> Option<DesktopPanelKind> {
        self.active_panel
    }

    /// Adds the immutable window-management preferences for this render frame.
    pub fn with_window_management(
        mut self,
        preferences: aurea_desktop_api::window_management::WindowManagementPreferences,
        active_workspace: usize,
    ) -> Self {
        self.window_management = preferences;
        self.active_workspace = active_workspace.min(3);
        self
    }

    /// Returns the window-management preferences captured for this frame.
    pub fn window_management(
        &self,
    ) -> aurea_desktop_api::window_management::WindowManagementPreferences {
        self.window_management
    }

    /// Returns the active workspace captured for this frame.
    pub fn active_workspace(&self) -> usize {
        self.active_workspace
    }

    /// Adds the active first-party interface locale to this immutable frame.
    pub fn with_locale_tag(mut self, language_tag: &str) -> Self {
        self.locale = Locale::from_language_tag(language_tag);
        self
    }

    /// Returns the active locale captured for this render frame.
    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// Adds the immutable power-confirmation content captured for this frame.
    pub fn with_power_confirmation(
        mut self,
        presentation: Option<PowerConfirmationPresentation>,
    ) -> Self {
        self.power_confirmation = presentation;
        self
    }

    /// Returns the power request presentation captured for this frame.
    pub fn power_confirmation(&self) -> Option<PowerConfirmationPresentation> {
        self.power_confirmation
    }

    /// Adds the one-based workspace number while its transient OSD is visible.
    pub fn with_workspace_osd(mut self, workspace: Option<u8>) -> Self {
        self.workspace_osd = workspace;
        self
    }

    /// Returns the workspace number captured for this frame's OSD.
    pub fn workspace_osd(&self) -> Option<u8> {
        self.workspace_osd
    }

    /// Adds the eased progress and direction for a transient workspace transition.
    pub fn with_workspace_transition(mut self, transition: Option<(f64, i8)>) -> Self {
        self.workspace_transition = transition;
        self
    }

    /// Returns the eased progress and direction for the active transition.
    pub fn workspace_transition(&self) -> Option<(f64, i8)> {
        self.workspace_transition
    }

    /// Adds immutable window-drag preview geometry to this render snapshot.
    pub fn with_drag_preview(mut self, preview: Option<crate::tiling::drag::DragPreview>) -> Self {
        self.drag_preview = preview;
        self
    }

    /// Returns the drag preview captured for this frame.
    pub fn drag_preview(&self) -> Option<crate::tiling::drag::DragPreview> {
        self.drag_preview
    }

    /// Captures the shared desktop reduced-motion preference for overlay rendering.
    pub fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    /// Returns the reduced-motion policy captured for this frame.
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Captures the system opaque-material policy for floating shell surfaces.
    pub fn with_reduced_transparency(mut self, reduced: bool) -> Self {
        self.reduced_transparency = reduced;
        self
    }

    /// Returns the reduced-transparency policy captured for this frame.
    pub fn reduced_transparency(&self) -> bool {
        self.reduced_transparency
    }

    /// Adds the current Snap Assist chooser geometry to this render snapshot.
    pub fn with_snap_assist(mut self, mut presentation: Option<SnapAssistPresentation>) -> Self {
        if let Some(presentation) = presentation.as_mut() {
            presentation.candidate_titles = presentation
                .candidate_ids
                .iter()
                .map(|surface_id| {
                    self.window_chrome
                        .iter()
                        .find(|window| &window.surface_id == surface_id)
                        .map(|window| window.title.clone())
                        .filter(|title| !title.trim().is_empty())
                        .unwrap_or_else(|| {
                            SettingsText::UntitledWindow.resolve(self.locale).to_owned()
                        })
                })
                .collect();
        }
        self.snap_assist = presentation;
        self
    }

    /// Captures active-workspace Snap group membership for Overview artwork.
    pub fn with_snap_groups(mut self, groups: Vec<(String, usize)>) -> Self {
        self.snap_group_members = groups;
        self
    }

    /// Returns the number of windows in the Snap group containing this preview.
    pub fn snap_group_member_count(&self, surface_id: &str) -> Option<usize> {
        self.snap_group_members
            .iter()
            .find_map(|(member, count)| (member == surface_id).then_some(*count))
    }

    /// Returns the Snap Assist chooser geometry when an offer is active.
    pub fn snap_assist(&self) -> Option<&SnapAssistPresentation> {
        self.snap_assist.as_ref()
    }

    /// Returns the physical horizontal offset for the incoming workspace scene.
    ///
    /// The incoming scene starts just outside the output and settles at zero.
    pub fn workspace_transition_offset(&self, output_width: u32) -> i32 {
        let Some((progress, direction)) = self.workspace_transition else {
            return 0;
        };
        let remaining = (1.0 - progress.clamp(0.0, 1.0)) * f64::from(output_width);
        (remaining * f64::from(direction.signum())).round() as i32
    }

    /// Returns the context-menu geometry captured for this frame, if open.
    pub fn context_menu(&self) -> Option<&DesktopContextMenuLayout> {
        self.context_menu.as_ref()
    }

    /// Returns the appearance variant captured for the context menu.
    pub fn context_menu_theme(&self) -> DesktopTheme {
        self.context_menu_theme
    }

    /// Adds the client-provided cursor surface at the pointer's global location.
    ///
    /// Wayland defines the cursor surface origin as pointer location minus its
    /// surface-local hotspot. Keeping it in the scene makes it use the same
    /// validated SHM upload/cache and output clipping path as other surfaces.
    pub fn with_cursor(
        mut self,
        status: &CursorImageStatus,
        pointer_location: Option<Point<f64, Logical>>,
        native_cursor_scale: f64,
    ) -> Self {
        self.native_cursor_scale = if native_cursor_scale.is_finite() {
            native_cursor_scale.clamp(1.0, 3.0)
        } else {
            1.0
        };
        let Some(pointer_location) = pointer_location else {
            return self;
        };

        // Caption hover is derived from the same API hit geometry as clicks.
        // This keeps visual feedback and activation aligned at every scale.
        for window in &mut self.window_chrome {
            let local_x = pointer_location.x - f64::from(window.location.x);
            let local_y = pointer_location.y - f64::from(window.location.y);
            window.hovered_control = aurea_desktop_api::window_chrome::caption_action_at(
                local_x,
                local_y,
                f64::from(window.size.w),
                f64::from(window.size.h),
            );
        }

        let cursor_anchor = pointer_location.to_i32_round::<i32>();

        match status {
            CursorImageStatus::Hidden => {}
            CursorImageStatus::Named(icon) => {
                self.native_cursor_location = Some(cursor::default_cursor_origin(pointer_location));
                self.native_cursor_pointer_location = Some(pointer_location);
                self.native_cursor_asset =
                    Some(crate::input::cursor_theme::asset_name_for_icon(icon.name()));
            }
            CursorImageStatus::Surface(surface) => {
                if !surface.alive() {
                    return self;
                }

                let hotspot = with_states(surface, |states| {
                    states.data_map.get::<CursorImageSurfaceData>().map(|data| {
                        data.lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .hotspot
                    })
                });

                let Some(hotspot) = hotspot else {
                    return self;
                };

                let location: Point<i32, Logical> =
                    (pointer_location - hotspot.to_f64()).to_i32_round();
                self.cursor_surface = Some((surface.clone(), location, cursor_anchor));
            }
        }

        self
    }

    /// Returns the compositor-owned cursor origin in global logical coordinates.
    ///
    /// Client-provided cursor surfaces are kept in the regular Wayland surface tree.
    pub fn native_cursor_location(&self) -> Option<Point<i32, Logical>> {
        self.native_cursor_location
    }

    /// Returns the global logical pointer position used to anchor a named cursor.
    pub fn native_cursor_pointer_location(&self) -> Option<Point<f64, Logical>> {
        self.native_cursor_pointer_location
    }

    /// Returns the canonical AureaOS asset selected for a named cursor.
    pub fn native_cursor_asset(&self) -> Option<&'static str> {
        self.native_cursor_asset
    }

    /// Returns the current scale for the compositor-owned cursor image.
    pub fn native_cursor_scale(&self) -> f64 {
        self.native_cursor_scale
    }

    /// Adds the short-lived historical positions used by the native cursor trail.
    pub fn with_cursor_trail(mut self, samples: Vec<CursorTrailSample>) -> Self {
        self.cursor_trail = samples;
        self
    }

    /// Returns newest-first cursor trail samples for this render frame.
    pub fn cursor_trail(&self) -> &[CursorTrailSample] {
        &self.cursor_trail
    }

    /// Returns the toplevel surfaces in this scene.
    pub fn toplevels(&self) -> impl Iterator<Item = &'a ToplevelSurface> + '_ {
        self.toplevels.iter().map(|toplevel| toplevel.surface)
    }

    /// Returns caption geometry captured for this render frame.
    pub fn window_chrome(&self) -> &[WindowChromePresentation] {
        &self.window_chrome
    }

    /// Returns tab-strip geometry captured for this render frame.
    pub fn tab_groups(&self) -> &[TabGroupPresentation] {
        &self.tab_groups
    }

    /// Returns the number of mapped toplevels in this scene.
    pub fn len(&self) -> usize {
        self.toplevels.len()
    }

    /// Returns whether this scene contains no mapped toplevels.
    pub fn is_empty(&self) -> bool {
        self.toplevels.is_empty()
    }
}

#[cfg(test)]
mod cursor_scene_tests {
    use super::*;
    use crate::window_manager::WindowManager;

    #[test]
    fn active_locale_is_carried_into_the_immutable_render_scene() {
        let windows = WindowManager::new();
        let scene = RenderScene::from_window_manager(&windows).with_locale_tag("it-IT");
        assert_eq!(scene.locale(), Locale::Italian);

        let scene = scene.with_locale_tag("en-GB");
        assert_eq!(scene.locale(), Locale::EnglishUnitedKingdom);
    }

    #[test]
    fn default_named_cursor_is_present_in_the_scene_at_the_pointer_location() {
        let windows = WindowManager::new();
        let pointer = Point::<f64, Logical>::from((640.0, 360.0));
        let status = CursorImageStatus::default_named();

        let scene =
            RenderScene::from_window_manager(&windows).with_cursor(&status, Some(pointer), 1.0);

        assert_eq!(
            scene.native_cursor_location(),
            Some(cursor::default_cursor_origin(pointer))
        );
        assert_eq!(scene.native_cursor_pointer_location(), Some(pointer));
        assert_eq!(scene.native_cursor_asset(), Some("default"));
    }

    #[test]
    fn named_cursor_selection_is_carried_into_the_render_scene() {
        let windows = WindowManager::new();
        let pointer = Point::<f64, Logical>::from((640.0, 360.0));
        let status = CursorImageStatus::Named(smithay::input::pointer::CursorIcon::Help);

        let scene =
            RenderScene::from_window_manager(&windows).with_cursor(&status, Some(pointer), 1.0);

        assert_eq!(scene.native_cursor_asset(), Some("help"));
    }

    #[test]
    fn missing_pointer_location_does_not_create_a_cursor_rectangle() {
        let windows = WindowManager::new();
        let status = CursorImageStatus::default_named();

        let scene = RenderScene::from_window_manager(&windows).with_cursor(&status, None, 1.0);

        assert_eq!(scene.native_cursor_location(), None);
    }

    #[test]
    fn explicitly_hidden_cursor_is_not_rendered() {
        let windows = WindowManager::new();
        let pointer = Point::<f64, Logical>::from((640.0, 360.0));

        let scene = RenderScene::from_window_manager(&windows).with_cursor(
            &CursorImageStatus::Hidden,
            Some(pointer),
            1.0,
        );

        assert_eq!(scene.native_cursor_location(), None);
        assert_eq!(scene.native_cursor_pointer_location(), None);
        assert_eq!(scene.native_cursor_asset(), None);
    }
}
