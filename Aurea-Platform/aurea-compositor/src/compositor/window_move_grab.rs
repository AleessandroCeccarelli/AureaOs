// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Caption and Alt+primary-button window movement integrated with Smithay pointer grabs.
//!
//! Caption drags start on the title bar; Alt+left remains an additional
//! compositor-wide movement shortcut. Other grabs retain their ownership.

use smithay::{
    backend::input::ButtonState,
    input::pointer::{
        AxisFrame, ButtonEvent, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
        GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
        GestureSwipeEndEvent, GestureSwipeUpdateEvent, GrabStartData, MotionEvent, PointerGrab,
        PointerInnerHandle, RelativeMotionEvent,
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point},
};

use crate::tiling::{
    TileRect,
    drag::{
        SnapPreview, SnapTarget, WindowSplitPreview,
        controller::{DragUpdate, MoveDragController},
        split_preview_over_window,
    },
};

use super::AureaCompositor;
use crate::window_manager::WorkspaceId;

const PRIMARY_BUTTON: u32 = 0x110;
const MOVE_THRESHOLD: f64 = 6.0;
const RESIZE_HIT_BAND: f64 = 10.0;

#[derive(Debug, Clone, Copy)]
struct TilingResizeGrab {
    output_id: crate::output::OutputId,
    area: TileRect,
    axis: crate::tiling::SplitAxis,
    gap: i32,
}

/// State for one implicit click grab, optionally promoted to a compositor move.
pub(crate) struct WindowMoveGrab {
    start_data: GrabStartData<AureaCompositor>,
    surface: Option<WlSurface>,
    drag: Option<MoveDragController>,
    pending_press: Option<ButtonEvent>,
    snap_preview: Option<SnapPreview>,
    split_preview: Option<(WlSurface, WindowSplitPreview)>,
    snap_bar: Option<crate::tiling::snap_bar::SnapBarLayout>,
    selected_snap_preset: Option<crate::tiling::snap_layout::SnapLayoutPreset>,
    resize: Option<TilingResizeGrab>,
    workspace_id: WorkspaceId,
    cancelled: bool,
}

impl WindowMoveGrab {
    /// Creates a move grab candidate for an Alt+left press on a mapped
    /// active-workspace toplevel. The caller installs it only when eligible.
    pub(crate) fn new(
        compositor: &AureaCompositor,
        start_data: GrabStartData<AureaCompositor>,
    ) -> Self {
        let alt_pressed = compositor
            .seat
            .get_keyboard()
            .is_some_and(|keyboard| keyboard.modifier_state().alt);
        let surface = (alt_pressed && start_data.button == PRIMARY_BUTTON)
            .then(|| {
                start_data
                    .focus
                    .as_ref()
                    .map(|(surface, _)| surface.clone())
            })
            .flatten();
        Self::new_for_surface(compositor, start_data, surface)
    }

    /// Creates a move grab from the title bar without requiring Alt.
    pub(crate) fn new_caption_move(
        compositor: &AureaCompositor,
        start_data: GrabStartData<AureaCompositor>,
        surface: WlSurface,
    ) -> Self {
        Self::new_for_surface(compositor, start_data, Some(surface))
    }

    fn new_for_surface(
        compositor: &AureaCompositor,
        start_data: GrabStartData<AureaCompositor>,
        surface: Option<WlSurface>,
    ) -> Self {
        let drag = surface.as_ref().and_then(|surface| {
            let ((x, y), (width, height)) = compositor
                .window_manager
                .mapped_toplevel_drag_geometry(surface)?;
            let window = TileRect::new(x, y, width, height)?;
            MoveDragController::begin(
                (start_data.location.x, start_data.location.y),
                window,
                MOVE_THRESHOLD,
            )
        });
        let surface = drag.as_ref().and(surface);
        Self {
            start_data,
            surface,
            drag,
            pending_press: None,
            snap_preview: None,
            split_preview: None,
            snap_bar: None,
            selected_snap_preset: None,
            resize: None,
            workspace_id: compositor.window_manager.active_workspace_id(),
            cancelled: false,
        }
    }

    /// Creates a divider-resize grab when the primary split of a manual
    /// two-window layout is hit. Other layouts keep normal pointer ownership.
    pub(crate) fn new_tiling_resize(
        compositor: &AureaCompositor,
        start_data: GrabStartData<AureaCompositor>,
    ) -> Self {
        let workspace = compositor.window_manager.active_workspace();
        let config = compositor.tiling_configs[workspace];
        let mut resize = None;

        if config.mode == crate::tiling::TilingMode::Manual
            && let Some(area) = Self::output_at(compositor, start_data.location)
        {
            // The primary split is output-local: unrelated windows on
            // other monitors must not disable divider resizing here.
            // With more than two windows, the first two tile-order entries
            // still bound the workspace's master/stack divider.
            let windows: Vec<WlSurface> = compositor
                .window_manager
                .mapped_toplevels_for_tiling()
                .into_iter()
                .filter(|(_, location)| {
                    location.x >= area.x
                        && location.y >= area.y
                        && location.x < area.x.saturating_add(area.width)
                        && location.y < area.y.saturating_add(area.height)
                })
                .map(|(surface, _)| surface.wl_surface().clone())
                .collect();
            if windows.len() >= 2 {
                let first = &windows[0];
                let second = &windows[1];
                if let (Some(((x1, y1), (w1, h1))), Some(((x2, y2), (w2, h2)))) = (
                    compositor
                        .window_manager
                        .mapped_toplevel_drag_geometry(first),
                    compositor
                        .window_manager
                        .mapped_toplevel_drag_geometry(second),
                ) {
                    let gap = config.gap.clamp(0, 128);
                    let divider = match config.axis {
                        crate::tiling::SplitAxis::Horizontal => {
                            let edge = x1.saturating_add(w1);
                            let center = (f64::from(edge) + f64::from(x2)) / 2.0;
                            (start_data.location.x - center).abs() <= RESIZE_HIT_BAND
                                && (y1 - y2).abs() <= RESIZE_HIT_BAND as i32
                                && h1 > 0
                                && h2 > 0
                        }
                        crate::tiling::SplitAxis::Vertical => {
                            let edge = y1.saturating_add(h1);
                            let center = (f64::from(edge) + f64::from(y2)) / 2.0;
                            (start_data.location.y - center).abs() <= RESIZE_HIT_BAND
                                && (x1 - x2).abs() <= RESIZE_HIT_BAND as i32
                                && w1 > 0
                                && w2 > 0
                        }
                    };
                    if divider
                        && let Some((output_id, current_area)) =
                            Self::output_at_with_id(compositor, start_data.location)
                        && current_area == area
                    {
                        resize = Some(TilingResizeGrab {
                            output_id,
                            area,
                            axis: config.axis,
                            gap,
                        });
                    }
                }
            }
        }

        Self {
            start_data,
            surface: None,
            drag: None,
            pending_press: None,
            snap_preview: None,
            split_preview: None,
            snap_bar: None,
            selected_snap_preset: None,
            resize,
            workspace_id: compositor.window_manager.active_workspace_id(),
            cancelled: false,
        }
    }

    /// Resolves the logical output identity and rectangle under the pointer.
    fn output_at_with_id(
        compositor: &AureaCompositor,
        location: Point<f64, Logical>,
    ) -> Option<(crate::output::OutputId, TileRect)> {
        compositor
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .find_map(|output| {
                let bounds = compositor
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                let rect = TileRect::new(origin.x, origin.y, size.width, size.height)?;
                let right = rect.x.saturating_add(rect.width);
                let bottom = rect.y.saturating_add(rect.height);
                (location.x >= f64::from(rect.x)
                    && location.x < f64::from(right)
                    && location.y >= f64::from(rect.y)
                    && location.y < f64::from(bottom))
                .then_some((output.id(), rect))
            })
    }

    /// Resolves only the rectangle when output identity is not retained.
    fn output_at(compositor: &AureaCompositor, location: Point<f64, Logical>) -> Option<TileRect> {
        Self::output_at_with_id(compositor, location).map(|(_, bounds)| bounds)
    }

    /// Confirms that a resize grab still belongs to the same enabled output
    /// with exactly the same logical geometry after hotplug or mode changes.
    fn resize_output_is_current(compositor: &AureaCompositor, resize: TilingResizeGrab) -> bool {
        compositor
            .output_manager
            .registry()
            .iter()
            .find(|output| output.id() == resize.output_id && output.is_enabled())
            .and_then(|output| {
                let bounds = compositor
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                TileRect::new(origin.x, origin.y, size.width, size.height)
            })
            == Some(resize.area)
    }

    /// Finds the topmost mapped toplevel under the pointer, excluding the
    /// window currently being moved.
    fn split_target_at(
        compositor: &AureaCompositor,
        location: Point<f64, Logical>,
        dragged_surface: &WlSurface,
    ) -> Option<(WlSurface, TileRect)> {
        let windows: Vec<_> = compositor
            .window_manager
            .visible_toplevels_with_location()
            .collect();

        windows.into_iter().rev().find_map(|(toplevel, _)| {
            let surface = toplevel.wl_surface();
            if surface == dragged_surface {
                return None;
            }

            let ((x, y), (width, height)) = compositor
                .window_manager
                .mapped_toplevel_drag_geometry(surface)?;
            let rect = TileRect::new(x, y, width, height)?;
            let right = rect.x.saturating_add(rect.width);
            let bottom = rect.y.saturating_add(rect.height);
            let contains = location.x >= f64::from(rect.x)
                && location.x < f64::from(right)
                && location.y >= f64::from(rect.y)
                && location.y < f64::from(bottom);
            contains.then(|| (surface.clone(), rect))
        })
    }

    /// Applies a geometry update to the compositor-owned toplevel.
    fn update_window(&mut self, compositor: &mut AureaCompositor, location: Point<f64, Logical>) {
        if compositor.window_manager.active_workspace_id() != self.workspace_id {
            self.cancelled = true;
            self.finish(compositor);
            self.drag = None;
            self.surface = None;
            self.snap_preview = None;
            self.split_preview = None;
            self.snap_bar = None;
            self.selected_snap_preset = None;
            return;
        }
        if self.cancelled {
            return;
        }
        let (Some(surface), Some(drag)) = (&self.surface, &mut self.drag) else {
            return;
        };

        let gap = compositor.tiling_configs[compositor.window_manager.active_workspace()].gap;
        let output = Self::output_at(compositor, location);
        let Some(DragUpdate::Active { window, snap }) =
            drag.update((location.x, location.y), output, gap)
        else {
            return;
        };
        // Once the threshold is crossed, the user's explicit move detaches
        // this toplevel from automatic tiling. A later split drop can reattach it.
        compositor
            .window_manager
            .set_toplevel_floating(surface, true);
        let snap_enabled = compositor
            .tiling_settings
            .window_management()
            .snapshot()
            .snap_enabled;

        // The Snap Bar extends well below the top-edge activation band. Keep
        // the top snap target alive while the pointer traverses its floating
        // panel, otherwise the lower row disappears before it can be selected.
        let bar_layout = snap_enabled.then_some(output).flatten().and_then(|bounds| {
            crate::tiling::snap_bar::SnapBarLayout::centered_at_top(bounds, 24, 12)
                .map(|bar| (bounds, bar))
        });
        let pointer_over_bar = bar_layout.as_ref().is_some_and(|(_, bar)| {
            let right = bar.bounds.x.saturating_add(bar.bounds.width);
            let bottom = bar.bounds.y.saturating_add(bar.bounds.height);
            location.x >= f64::from(bar.bounds.x)
                && location.x < f64::from(right)
                && location.y >= f64::from(bar.bounds.y)
                && location.y < f64::from(bottom)
        });
        let snap = snap.or_else(|| {
            pointer_over_bar
                .then(|| {
                    let (bounds, _) = bar_layout.as_ref()?;
                    crate::tiling::drag::preview_at(
                        (
                            f64::from(bounds.x) + f64::from(bounds.width) / 2.0,
                            f64::from(bounds.y) + 1.0,
                        ),
                        *bounds,
                        gap,
                    )
                })
                .flatten()
        });
        self.snap_preview = snap_enabled.then_some(snap).flatten();
        self.snap_bar = self
            .snap_preview
            .filter(|preview| preview.target == SnapTarget::Top)
            .and_then(|_| bar_layout.map(|(_, bar)| bar));
        self.selected_snap_preset = self
            .snap_bar
            .as_ref()
            .and_then(|bar| bar.preset_at((location.x, location.y)));
        self.split_preview = if snap_enabled && self.snap_preview.is_none() {
            Self::split_target_at(compositor, location, surface).and_then(|(target, rect)| {
                let preview = split_preview_over_window(
                    (location.x, location.y),
                    rect,
                    gap,
                    crate::window_manager::WindowManager::MIN_WINDOW_WIDTH,
                    crate::window_manager::WindowManager::MIN_WINDOW_HEIGHT,
                )?;
                Some((target, preview))
            })
        } else {
            None
        };
        let next_preview = self
            .snap_preview
            .map(|preview| {
                let drag_preview = crate::tiling::drag::DragPreview::snap(preview.rect);
                self.snap_bar.map_or(drag_preview, |bar| {
                    drag_preview.with_snap_bar(bar, self.selected_snap_preset)
                })
            })
            .or_else(|| {
                self.split_preview
                    .as_ref()
                    .map(|(_, preview)| crate::tiling::drag::DragPreview::split(*preview))
            });

        // Pointer motion can arrive much faster than the preview animation.
        // Preserve its original start time while the target geometry is stable;
        // otherwise every motion sample restarts the entrance pulse and it
        // never reaches its settled opacity during a continuous drag.
        let mut next_preview = next_preview;
        if let (Some(current), Some(next)) = (compositor.window_drag_preview, next_preview.as_mut())
        {
            // A card hover change is interaction state, not new preview geometry.
            // Keep the bar's entrance timeline running while only its selected
            // preset changes, so moving across cards never fades the whole panel.
            let same_geometry = current.primary == next.primary
                && current.secondary == next.secondary
                && current.snap_bar.map(|(bar, _)| bar) == next.snap_bar.map(|(bar, _)| bar);
            if same_geometry {
                next.started_at = current.started_at;
                let same_selection = current.snap_bar.map(|(_, selected)| selected)
                    == next.snap_bar.map(|(_, selected)| selected);
                if same_selection {
                    next.snap_bar_selection_started_at = current.snap_bar_selection_started_at;
                }
            }
        }
        if compositor.window_drag_preview != next_preview {
            compositor.window_drag_preview = next_preview;
        }

        if compositor
            .window_manager
            .set_toplevel_location(surface, (window.x, window.y))
        {
            compositor.synchronize_native_window_geometry(surface);
            compositor.request_all_output_frames();
        }
    }

    pub(crate) fn is_window_move(&self) -> bool {
        self.drag.is_some()
    }

    pub(crate) fn is_tiling_resize(&self) -> bool {
        self.resize.is_some()
    }

    fn update_tiling_resize(
        &mut self,
        compositor: &mut AureaCompositor,
        location: Point<f64, Logical>,
    ) {
        if compositor.window_manager.active_workspace_id() != self.workspace_id {
            self.cancelled = true;
            self.finish(compositor);
            return;
        }
        if self.cancelled {
            return;
        }
        let Some(resize) = self.resize else {
            return;
        };
        if !Self::resize_output_is_current(compositor, resize) {
            self.cancelled = true;
            self.finish(compositor);
            return;
        }
        let (position, extent, minimum) = match resize.axis {
            crate::tiling::SplitAxis::Horizontal => (
                location.x,
                resize.area.x,
                crate::window_manager::WindowManager::MIN_WINDOW_WIDTH,
            ),
            crate::tiling::SplitAxis::Vertical => (
                location.y,
                resize.area.y,
                crate::window_manager::WindowManager::MIN_WINDOW_HEIGHT,
            ),
        };
        let available = match resize.axis {
            crate::tiling::SplitAxis::Horizontal => resize
                .area
                .width
                .saturating_sub(resize.gap.saturating_mul(3)),
            crate::tiling::SplitAxis::Vertical => resize
                .area
                .height
                .saturating_sub(resize.gap.saturating_mul(3)),
        };
        if available < minimum.saturating_mul(2) {
            return;
        }
        let inset_origin = extent.saturating_add(resize.gap);
        let leading =
            (position - f64::from(inset_origin) - f64::from(resize.gap) / 2.0).round() as i32;
        let raw =
            (i64::from(leading).saturating_mul(1000) / i64::from(available)).clamp(0, 1000) as u16;
        let min_ratio = ((i64::from(minimum) * 1000 + i64::from(available) - 1)
            / i64::from(available))
        .clamp(100, 500) as u16;
        let max_ratio = 1000u16.saturating_sub(min_ratio).min(900);
        let ratio = raw.clamp(min_ratio, max_ratio);
        let workspace = compositor.window_manager.active_workspace();
        // set_workspace_tiling_ratio owns the retile and frame scheduling;
        // do not enqueue a second redraw for the same pointer sample.
        compositor.set_workspace_tiling_ratio(workspace, ratio);
    }

    fn finish(&mut self, compositor: &mut AureaCompositor) {
        if let Some(drag) = &mut self.drag {
            drag.finish();
        }
        compositor.window_drag_preview = None;
        self.resize = None;
    }
}

impl PointerGrab<AureaCompositor> for WindowMoveGrab {
    fn motion(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        _focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        if self.resize.is_some() {
            self.update_tiling_resize(compositor, event.location);
        } else {
            self.update_window(compositor, event.location);
        }

        // Keep the original implicit-click focus while the grab is active,
        // except after a workspace switch: that surface is no longer part of
        // the visible scene and must not regain pointer focus during cancellation.
        let focus = if self.cancelled {
            None
        } else {
            self.start_data.focus.clone()
        };
        handle.motion(compositor, focus, event);
    }

    fn relative_motion(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        // Relative-motion events carry their own focus argument. Keep the
        // cancellation rule consistent with absolute motion so a workspace
        // switch cannot continue delivering pointer-relative input to a
        // surface that is no longer visible.
        let focus = if self.cancelled { None } else { focus };
        handle.relative_motion(compositor, focus, event);
    }

    fn button(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &ButtonEvent,
    ) {
        if compositor.window_manager.active_workspace_id() != self.workspace_id {
            self.cancelled = true;
            self.finish(compositor);
            self.drag = None;
            self.surface = None;
            self.snap_preview = None;
            self.split_preview = None;
            self.snap_bar = None;
            self.selected_snap_preset = None;
            self.resize = None;
        }
        if self.cancelled && event.button == PRIMARY_BUTTON {
            if event.state == ButtonState::Released && handle.current_pressed().is_empty() {
                self.pending_press = None;
                handle.unset_grab(self, compositor, event.serial, event.time, true);
            }
            return;
        }
        if self.resize.is_some() && event.button == PRIMARY_BUTTON {
            // The divider is compositor-owned input. Do not leak its press or
            // release to the surface underneath the gap: doing so can trigger
            // an application click while the user is resizing the layout.
            if event.state == ButtonState::Released && handle.current_pressed().is_empty() {
                handle.unset_grab(self, compositor, event.serial, event.time, true);
            }
            return;
        }

        let is_move_button = self.drag.is_some() && event.button == PRIMARY_BUTTON;
        if is_move_button {
            match event.state {
                ButtonState::Pressed => {
                    // Hold the original press until release. If the threshold was
                    // never crossed, replay it so Alt+click remains an ordinary click.
                    self.pending_press = Some(*event);
                }
                ButtonState::Released => {
                    let moved = self
                        .drag
                        .as_ref()
                        .is_some_and(MoveDragController::is_active);
                    self.finish(compositor);

                    if moved {
                        if let (Some(surface), Some(preview)) =
                            (self.surface.as_ref(), self.snap_preview.take())
                        {
                            let snap_assist_target = self
                                .snap_bar
                                .as_ref()
                                .zip(self.selected_snap_preset)
                                .map(|(bar, preset)| (preset, bar.output));
                            let gap = compositor.tiling_configs
                                [compositor.window_manager.active_workspace()]
                            .gap;
                            let selected_zone = snap_assist_target
                                .and_then(|(preset, output)| preset.primary_zone(output, gap));
                            let rect = selected_zone.unwrap_or(preview.rect);
                            let placed = compositor
                                .window_manager
                                .set_toplevel_floating(surface, true)
                                && compositor.window_manager.set_toplevel_geometry(
                                    surface,
                                    (rect.x, rect.y),
                                    (rect.width, rect.height),
                                );
                            if placed {
                                compositor.synchronize_native_window_geometry(surface);
                                if let Some((preset, output)) = snap_assist_target {
                                    compositor.open_snap_assist(surface, preset, output, gap, rect);
                                } else {
                                    compositor.request_all_output_frames();
                                }
                            }
                        } else if let (Some(surface), Some((target, preview))) =
                            (self.surface.as_ref(), self.split_preview.take())
                        {
                            compositor.window_manager.set_toplevel_geometry(
                                &target,
                                (preview.target_rect.x, preview.target_rect.y),
                                (preview.target_rect.width, preview.target_rect.height),
                            );
                            compositor.window_manager.set_toplevel_geometry(
                                surface,
                                (preview.dragged_rect.x, preview.dragged_rect.y),
                                (preview.dragged_rect.width, preview.dragged_rect.height),
                            );
                            compositor
                                .window_manager
                                .set_toplevel_floating(&target, false);
                            compositor
                                .window_manager
                                .set_toplevel_floating(surface, false);
                            compositor
                                .window_manager
                                .swap_tiling_order(surface, &target);
                            compositor.synchronize_native_window_geometry(&target);
                            compositor.synchronize_native_window_geometry(surface);
                            compositor.request_all_output_frames();
                        }
                    }

                    if !moved {
                        if let Some(press) = self.pending_press.take() {
                            handle.button(compositor, &press);
                        }
                        handle.button(compositor, event);
                    } else {
                        self.pending_press = None;
                    }

                    if handle.current_pressed().is_empty() {
                        handle.unset_grab(self, compositor, event.serial, event.time, true);
                    }
                }
            }
            return;
        }

        handle.button(compositor, event);
        if handle.current_pressed().is_empty() {
            handle.unset_grab(self, compositor, event.serial, event.time, false);
        }
    }

    fn axis(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        details: AxisFrame,
    ) {
        handle.axis(compositor, details);
    }

    fn frame(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
    ) {
        handle.frame(compositor);
    }

    fn gesture_swipe_begin(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &GestureSwipeBeginEvent,
    ) {
        handle.gesture_swipe_begin(compositor, event);
    }

    fn gesture_swipe_update(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &GestureSwipeUpdateEvent,
    ) {
        handle.gesture_swipe_update(compositor, event);
    }

    fn gesture_swipe_end(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &GestureSwipeEndEvent,
    ) {
        handle.gesture_swipe_end(compositor, event);
    }

    fn gesture_pinch_begin(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &GesturePinchBeginEvent,
    ) {
        handle.gesture_pinch_begin(compositor, event);
    }

    fn gesture_pinch_update(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &GesturePinchUpdateEvent,
    ) {
        handle.gesture_pinch_update(compositor, event);
    }

    fn gesture_pinch_end(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &GesturePinchEndEvent,
    ) {
        handle.gesture_pinch_end(compositor, event);
    }

    fn gesture_hold_begin(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &GestureHoldBeginEvent,
    ) {
        handle.gesture_hold_begin(compositor, event);
    }

    fn gesture_hold_end(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &GestureHoldEndEvent,
    ) {
        handle.gesture_hold_end(compositor, event);
    }

    fn start_data(&self) -> &GrabStartData<AureaCompositor> {
        &self.start_data
    }

    fn unset(&mut self, compositor: &mut AureaCompositor) {
        self.finish(compositor);
        compositor.request_all_output_frames();
    }
}
