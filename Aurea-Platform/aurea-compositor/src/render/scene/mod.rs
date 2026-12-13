// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Collects mapped surfaces into a renderable scene.

mod builder;
mod cursor;

mod shell;
mod emoji;
mod workspace;
mod system;


use super::{cursor, surface_tree};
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
    pub(super) desktop: DesktopSnapshot,
    pub(super) desktop_items: DesktopItemsSnapshot,
    pub(super) dock: Option<DockPresentation>,
    pub(super) dock_previews: Option<aurea_desktop_api::desktop::DockPreviewSnapshot>,
    pub(super) dock_motion: DockMotionPresentation,
    pub(super) launcher: LauncherPresentation,
    pub(super) context_menu: Option<DesktopContextMenuLayout>,
    pub(super) active_panel: Option<DesktopPanelKind>,
    pub(super) snap_layout_selected_index: usize,
    pub(super) emoji_picker_query: String,
    pub(super) emoji_picker_category: String,
    pub(super) emoji_picker_recents: Vec<String>,
    pub(super) emoji_picker_selected_index: usize,
    pub(super) emoji_picker_selected_variant_index: usize,
    pub(super) emoji_picker_input_availability: InputMethodAvailability,
    pub(super) power_confirmation: Option<PowerConfirmationPresentation>,
    pub(super) workspace_osd: Option<u8>,
    pub(super) workspace_transition: Option<(f64, i8)>,
    pub(super) drag_preview: Option<crate::tiling::drag::DragPreview>,
    pub(super) reduced_motion: bool,
    pub(super) reduced_transparency: bool,
    pub(super) snap_assist: Option<SnapAssistPresentation>,
    pub(super) context_menu_theme: DesktopTheme,
    pub(super) window_management: aurea_desktop_api::window_management::WindowManagementPreferences,
    pub(super) active_workspace: usize,
    pub(super) locale: Locale,
    pub(super) toplevels: Vec<RenderToplevel<'a>>,
    pub(super) keyboard_focus: Option<WindowFocusPresentation>,
    pub(super) window_style: aurea_desktop_api::window_style::WindowStyleSnapshot,
    pub(super) tab_groups: Vec<TabGroupPresentation>,
    pub(super) snap_group_members: Vec<(String, usize)>,
    pub(super) window_chrome: Vec<WindowChromePresentation>,
    pub(super) cursor_surface: Option<CursorSurfacePresentation>,
    pub(super) native_cursor_location: Option<Point<i32, Logical>>,
    pub(super) native_cursor_pointer_location: Option<Point<f64, Logical>>,
    pub(super) native_cursor_asset: Option<&'static str>,
    pub(super) native_cursor_scale: f64,
    pub(super) cursor_trail: Vec<CursorTrailSample>,
}

pub(super) struct RenderToplevel<'a> {
    pub(super) surface: &'a ToplevelSurface,
    pub(super) location: Point<i32, Logical>,
    pub(super) dock_window_id: u64,
    pub(super) transition: Option<WindowTransitionFrame>,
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





































































































    /// Returns the context-menu geometry captured for this frame, if open.
    pub fn context_menu(&self) -> Option<&DesktopContextMenuLayout> {
        self.context_menu.as_ref()
    }

    /// Returns the appearance variant captured for the context menu.
    pub fn context_menu_theme(&self) -> DesktopTheme {
        self.context_menu_theme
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
