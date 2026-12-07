// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Alt+primary-button window movement integrated with Smithay's implicit click grab.
//!
//! The grab is installed by SeatHandler::click_grab, so it participates in the
//! normal pointer-grab lifecycle instead of replacing popup or application grabs.
//! Ordinary clicks retain ClickGrab-compatible forwarding semantics.

use smithay::{
    backend::input::ButtonState,
    input::{
        SeatHandler,
        pointer::{
            AxisFrame, ButtonEvent, GrabStartData, GestureHoldBeginEvent, GestureHoldEndEvent,
            GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent,
            GestureSwipeBeginEvent, GestureSwipeEndEvent, GestureSwipeUpdateEvent, MotionEvent,
            PointerGrab, PointerInnerHandle, RelativeMotionEvent,
        },
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point},
};

use crate::tiling::{
    TileRect,
    drag::{SnapPreview, controller::{DragUpdate, MoveDragController}},
};

use super::AureaCompositor;

const PRIMARY_BUTTON: u32 = 0x110;
const MOVE_THRESHOLD: f64 = 6.0;

/// State for one implicit click grab, optionally promoted to a compositor move.
pub(crate) struct WindowMoveGrab {
    start_data: GrabStartData<AureaCompositor>,
    surface: Option<WlSurface>,
    drag: Option<MoveDragController>,
    pending_press: Option<ButtonEvent>,
    snap_preview: Option<SnapPreview>,
}

impl WindowMoveGrab {
    /// Builds the normal click grab, promoting only Alt+left-click on a mapped
    /// active-workspace toplevel to a window move gesture.
    pub(crate) fn new(
        compositor: &AureaCompositor,
        start_data: GrabStartData<AureaCompositor>,
    ) -> Self {
        let alt_pressed = compositor
            .seat
            .get_keyboard()
            .is_some_and(|keyboard| keyboard.modifier_state().alt);
        let surface = (alt_pressed && start_data.button == PRIMARY_BUTTON)
            .then(|| start_data.focus.as_ref().map(|(surface, _)| surface.clone()))
            .flatten();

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
        }
    }

    /// Resolves the logical output rectangle under the current pointer sample.
    fn output_at(
        compositor: &AureaCompositor,
        location: Point<f64, Logical>,
    ) -> Option<TileRect> {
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
                    .then_some(rect)
            })
    }

    /// Applies a geometry update to the compositor-owned toplevel.
    fn update_window(
        &mut self,
        compositor: &mut AureaCompositor,
        location: Point<f64, Logical>,
    ) {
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
        self.snap_preview = snap;

        if compositor
            .window_manager
            .set_toplevel_location(surface, (window.x, window.y))
        {
            compositor.request_all_output_frames();
        }
    }

    pub(crate) fn is_window_move(&self) -> bool {
        self.drag.is_some()
    }

    fn finish(&mut self) {
        if let Some(drag) = &mut self.drag {
            drag.finish();
        }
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
        self.update_window(compositor, event.location);

        // Keep the original implicit-click focus while the grab is active.
        // This preserves the established focus lifecycle for the seat.
        handle.motion(compositor, self.start_data.focus.clone(), event);
    }

    fn relative_motion(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(compositor, focus, event);
    }

    fn button(
        &mut self,
        compositor: &mut AureaCompositor,
        handle: &mut PointerInnerHandle<'_, AureaCompositor>,
        event: &ButtonEvent,
    ) {
        let is_move_button = self.drag.is_some() && event.button == PRIMARY_BUTTON;
        if is_move_button {
            match event.state {
                ButtonState::Pressed => {
                    // Hold the original press until release. If the threshold was
                    // never crossed, replay it so Alt+click remains an ordinary click.
                    self.pending_press = Some(*event);
                }
                ButtonState::Released => {
                    let moved = self.drag.as_ref().is_some_and(MoveDragController::is_active);
                    self.finish();

                    if moved {
                        if let (Some(surface), Some(preview)) =
                            (self.surface.as_ref(), self.snap_preview.take())
                        {
                            compositor.window_manager.set_toplevel_geometry(
                                surface,
                                (preview.rect.x, preview.rect.y),
                                (preview.rect.width, preview.rect.height),
                            );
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
        self.finish();
        compositor.request_all_output_frames();
    }
}
