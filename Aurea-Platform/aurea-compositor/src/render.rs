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
pub mod surface_tree;
pub mod text;

#[cfg(feature = "drm")]
use std::collections::HashMap;
use std::sync::Arc;

use crate::render::shm_buffer::ShmBufferSnapshot;
use surface_tree::{SurfaceTreeSnapshot, collect_surface_tree_ids, collect_surface_tree_snapshots};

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
    backend::renderer::{
        ImportAll, Renderer,
        element::{
            Kind,
            surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
        },
    },
    desktop::{PopupManager, Window, WindowSurfaceType, utils::under_from_surface_tree},
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::{IsAlive, Logical, Physical, Point},
    wayland::{
        compositor::with_states,
        shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData},
    },
};

use aurea_human_interfaces::localization::Locale;

use crate::{input::cursor_trail::CursorTrailSample, window_manager::WindowManager};

/// Immutable desktop, context-menu, mapped-surface and pointer state for one rendering pass.
pub struct RenderScene<'a> {
    desktop: DesktopSnapshot,
    desktop_items: DesktopItemsSnapshot,
    dock: Option<DockPresentation>,
    dock_motion: DockMotionPresentation,
    launcher: LauncherPresentation,
    context_menu: Option<DesktopContextMenuLayout>,
    active_panel: Option<DesktopPanelKind>,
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
    snap_assist: Option<SnapAssistPresentation>,
    context_menu_theme: DesktopTheme,
    window_management: aurea_desktop_api::window_management::WindowManagementPreferences,
    active_workspace: usize,
    locale: Locale,
    toplevels: Vec<RenderToplevel<'a>>,
    tab_groups: Vec<TabGroupPresentation>,
    window_chrome: Vec<WindowChromePresentation>,
    cursor_surface: Option<(WlSurface, Point<i32, Logical>, Point<i32, Logical>)>,
    native_cursor_location: Option<Point<i32, Logical>>,
    native_cursor_pointer_location: Option<Point<f64, Logical>>,
    native_cursor_asset: Option<&'static str>,
    native_cursor_scale: f64,
    cursor_trail: Vec<CursorTrailSample>,
}

struct RenderToplevel<'a> {
    surface: &'a ToplevelSurface,
    location: Point<i32, Logical>,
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
}

/// Output-independent geometry for one compositor-owned window caption.
#[derive(Clone, Debug)]
pub struct WindowChromePresentation {
    pub surface_id: String,
    pub location: Point<i32, Logical>,
    pub size: smithay::utils::Size<i32, Logical>,
    pub title: String,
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
    /// Builds a scene from the window manager's currently mapped toplevels.
    pub fn from_window_manager(window_manager: &'a WindowManager) -> Self {
        Self {
            desktop: DesktopSnapshot::new(
                crate::desktop::DesktopSurface::new(
                    crate::desktop::DesktopTheme::Light.desktop_color(),
                ),
                None,
            ),
            desktop_items: DesktopItemsSnapshot::default(),
            dock: None,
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
            snap_assist: None,
            context_menu_theme: DesktopTheme::Light,
            window_management:
                aurea_desktop_api::window_management::WindowManagementPreferences::default(),
            active_workspace: 0,
            locale: Locale::default(),
            toplevels: window_manager
                .visible_toplevels_with_location()
                .map(|(surface, location)| RenderToplevel { surface, location })
                .collect(),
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
                        }
                    })
                })
                .collect(),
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
                        .unwrap_or_else(|| "Finestra".to_owned())
                })
                .collect();
        }
        self.snap_assist = presentation;
        self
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

    /// Builds bounded previews from committed SHM buffers in mapped
    /// toplevel surface trees. The largest available tree buffer is used as
    /// a representative image; the full tree is not yet composited. DMA-BUF-
    /// only windows are omitted until a safe renderer-side capture path exists.
    pub fn window_preview_snapshots(
        &self,
        max_width: u32,
        max_height: u32,
    ) -> Vec<(String, u64, crate::render::shm_buffer::ShmBufferSnapshot)> {
        use std::hash::{Hash, Hasher};

        self.toplevels
            .iter()
            .filter_map(|toplevel| {
                let surface = toplevel.surface.wl_surface();
                let mut identity = std::collections::hash_map::DefaultHasher::new();
                surface.id().hash(&mut identity);
                let stable_id = format!("{:016x}", identity.finish());

                // A root surface may be bufferless while a client renders all
                // visible content through subsurfaces. Prefer the largest
                // committed SHM buffer in the complete tree as a useful
                // bounded preview until a composed multi-surface capture path
                // is available.
                let tree = collect_surface_tree_snapshots(surface, toplevel.location);
                let mut revision = std::collections::hash_map::DefaultHasher::new();
                let mut largest = None;
                for item in tree {
                    item.surface_id.hash(&mut revision);
                    item.revision.hash(&mut revision);
                    let area = u64::from(item.snapshot.width())
                        .saturating_mul(u64::from(item.snapshot.height()));
                    if largest.as_ref().is_none_or(
                        |(current_area, _): &(u64, Arc<ShmBufferSnapshot>)| area > *current_area,
                    ) {
                        largest = Some((area, Arc::clone(&item.snapshot)));
                    }
                }
                let (_, snapshot) = largest?;
                let thumbnail = snapshot.thumbnail(max_width, max_height).ok()?;
                Some((stable_id, revision.finish(), thumbnail))
            })
            .collect()
    }

    /// Returns the topmost client surface under a global logical pointer position.
    ///
    /// Smithay applies committed surface geometry and input regions, including
    /// subsurface stacking. The returned origin is in global logical coordinates.
    pub fn surface_under(
        &self,
        point: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<i32, Logical>, &'a ToplevelSurface)> {
        for toplevel in self.toplevels.iter().rev() {
            let root = toplevel.surface.wl_surface();
            let popups = PopupManager::popups_for_surface(root).collect::<Vec<_>>();

            // Smithay yields nested children before their parents; preserve that
            // order here so the deepest/topmost popup wins hit testing.
            for (popup, popup_offset) in popups {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                if let Some((surface, location)) = under_from_surface_tree(
                    popup.wl_surface(),
                    point,
                    popup_origin,
                    WindowSurfaceType::POPUP | WindowSurfaceType::SUBSURFACE,
                ) {
                    return Some((surface, location, toplevel.surface));
                }
            }

            if let Some((surface, location)) = under_from_surface_tree(
                root,
                point,
                toplevel.location,
                WindowSurfaceType::TOPLEVEL | WindowSurfaceType::SUBSURFACE,
            ) {
                return Some((surface, location, toplevel.surface));
            }
        }

        None
    }

    /// Returns the topmost toplevel containing a client surface at this point.
    pub fn toplevel_under(&self, point: Point<f64, Logical>) -> Option<&'a ToplevelSurface> {
        self.surface_under(point).map(|(_, _, toplevel)| toplevel)
    }

    /// Imports mapped toplevel surface trees as Smithay render elements.
    ///
    /// Window and output positions are stored in logical coordinates. Elements
    /// are positioned relative to the output origin and converted to physical
    /// pixels using the target output's scale factor.
    pub fn render_elements<R>(
        &self,
        renderer: &mut R,
        scale: f64,
        output_origin: (i32, i32),
        transition_offset: i32,
    ) -> Vec<WaylandSurfaceRenderElement<R>>
    where
        R: Renderer + ImportAll,
        R::TextureId: Clone + 'static,
    {
        let mut elements = Vec::new();

        // DrmCompositor consumes elements front-to-back. WindowManager stores
        // toplevels bottom-to-top, while Smithay's surface-tree renderer already
        // emits each tree from the nearest surface to the deepest subsurface.
        for toplevel in self.toplevels.iter().rev() {
            let location: Point<i32, Physical> = Point::<f64, Logical>::from((
                f64::from(toplevel.location.x) - f64::from(output_origin.0),
                f64::from(toplevel.location.y) - f64::from(output_origin.1),
            ))
            .to_physical(scale)
            .to_i32_round()
                + Point::<i32, Physical>::from((transition_offset, 0));

            let root = toplevel.surface.wl_surface();
            // PopupManager yields nested popups before their parents. Keep that
            // order so the visually topmost popup precedes its owner in the
            // front-to-back element list.
            for (popup, popup_offset) in PopupManager::popups_for_surface(root) {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                let popup_location: Point<i32, Physical> = Point::<f64, Logical>::from((
                    f64::from(popup_origin.x) - f64::from(output_origin.0),
                    f64::from(popup_origin.y) - f64::from(output_origin.1),
                ))
                .to_physical(scale)
                .to_i32_round()
                    + Point::<i32, Physical>::from((transition_offset, 0));

                elements.extend(render_elements_from_surface_tree(
                    renderer,
                    popup.wl_surface(),
                    popup_location,
                    scale,
                    1.0,
                    Kind::Unspecified,
                ));
            }

            elements.extend(render_elements_from_surface_tree(
                renderer,
                root,
                location,
                scale,
                1.0,
                Kind::Unspecified,
            ));
        }

        // A client-provided pointer surface is a distinct topmost scene layer.
        // Keep it in the same GLES/Smithay surface-tree path as application
        // content, but place it before the window elements in front-to-back order.
        if let Some((surface, location, _pointer_anchor)) = &self.cursor_surface {
            let cursor_location: Point<i32, Physical> = Point::<f64, Logical>::from((
                f64::from(location.x) - f64::from(output_origin.0),
                f64::from(location.y) - f64::from(output_origin.1),
            ))
            .to_physical(scale)
            .to_i32_round();

            let cursor_elements = render_elements_from_surface_tree(
                renderer,
                surface,
                cursor_location,
                scale,
                1.0,
                Kind::Cursor,
            );
            elements.splice(0..0, cursor_elements);
        }

        elements
    }

    /// Returns full identities for every surface in every mapped surface tree.
    ///
    /// Unlike shm_snapshots, this includes surfaces that currently have no
    /// attached SHM buffer and therefore cannot produce a render snapshot.
    pub fn surface_ids(&self) -> Vec<smithay::reexports::wayland_server::backend::ObjectId> {
        let mut surface_ids = Vec::new();
        for toplevel in &self.toplevels {
            let root = toplevel.surface.wl_surface();
            surface_ids.extend(collect_surface_tree_ids(root));
            for (popup, _) in PopupManager::popups_for_surface(root) {
                surface_ids.extend(collect_surface_tree_ids(popup.wl_surface()));
            }
        }

        if let Some((surface, _, _)) = &self.cursor_surface {
            surface_ids.extend(collect_surface_tree_ids(surface));
        }

        surface_ids
    }

    /// Returns owned SHM snapshots for every mapped surface in tree render order.
    ///
    /// Cursor snapshots are appended last so the GLES scene adapter draws them
    /// above application windows. Output clipping naturally handles monitors
    /// that do not intersect the cursor rectangle.
    pub fn shm_snapshots(&self) -> Vec<SurfaceTreeSnapshot> {
        let mut snapshots = Vec::new();
        for toplevel in &self.toplevels {
            let root = toplevel.surface.wl_surface();
            // The scene adapter consumes snapshots in vector order. Keep the
            // parent tree first so every popup is composited above its owner.
            snapshots.extend(collect_surface_tree_snapshots(root, toplevel.location));
            for (popup, popup_offset) in PopupManager::popups_for_surface(root) {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                snapshots.extend(collect_surface_tree_snapshots(
                    popup.wl_surface(),
                    popup_origin,
                ));
            }
        }

        if let Some((surface, location, cursor_anchor)) = &self.cursor_surface {
            let mut cursor_snapshots = collect_surface_tree_snapshots(surface, *location);
            for snapshot in &mut cursor_snapshots {
                snapshot.cursor_scale = self.native_cursor_scale;
                snapshot.cursor_anchor = Some(*cursor_anchor);
            }
            snapshots.extend(cursor_snapshots);
        }

        snapshots
    }

    /// Returns retained DMA-BUF snapshots in the same order as SHM surfaces.
    ///
    /// This is the renderer-facing acquisition boundary. The active GLES importer
    /// must validate device-specific format/modifier support before use.
    #[cfg(feature = "drm")]
    pub fn dmabuf_snapshots(&self) -> Vec<surface_tree::SurfaceTreeDmabufSnapshot> {
        let mut snapshots = Vec::new();
        for toplevel in &self.toplevels {
            let root = toplevel.surface.wl_surface();
            snapshots.extend(surface_tree::collect_surface_tree_dmabuf_snapshots(
                root,
                toplevel.location,
            ));
            for (popup, popup_offset) in PopupManager::popups_for_surface(root) {
                let popup_origin = toplevel.location + popup_offset - popup.geometry().loc;
                snapshots.extend(surface_tree::collect_surface_tree_dmabuf_snapshots(
                    popup.wl_surface(),
                    popup_origin,
                ));
            }
        }

        if let Some((surface, location, cursor_anchor)) = &self.cursor_surface {
            let mut cursor_snapshots =
                surface_tree::collect_surface_tree_dmabuf_snapshots(surface, *location);
            for snapshot in &mut cursor_snapshots {
                snapshot.is_cursor = true;
                snapshot.cursor_scale = self.native_cursor_scale;
                snapshot.cursor_anchor = Some(*cursor_anchor);
            }
            snapshots.extend(cursor_snapshots);
        }

        snapshots
    }

    /// Returns SHM and DMA-BUF snapshots in one authoritative surface stacking order.
    ///
    /// The renderer must consume this sequence rather than concatenating the
    /// separate SHM and DMA-BUF lists: doing so would move every DMA-BUF surface
    /// above every SHM surface and visibly break Wayland subsurface stacking.
    #[cfg(feature = "drm")]
    pub fn ordered_buffer_snapshots(&self) -> Vec<OrderedSurfaceBufferSnapshot> {
        let mut shm = self
            .shm_snapshots()
            .into_iter()
            .map(|snapshot| (snapshot.surface_id.clone(), snapshot))
            .collect::<HashMap<_, _>>();
        let mut dmabuf = self
            .dmabuf_snapshots()
            .into_iter()
            .map(|snapshot| (snapshot.surface_id.clone(), snapshot))
            .collect::<HashMap<_, _>>();

        self.surface_ids()
            .into_iter()
            .filter_map(|surface_id| {
                if let Some(snapshot) = shm.remove(&surface_id) {
                    Some(OrderedSurfaceBufferSnapshot::Shm(snapshot))
                } else {
                    dmabuf
                        .remove(&surface_id)
                        .map(OrderedSurfaceBufferSnapshot::Dmabuf)
                }
            })
            .collect()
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
