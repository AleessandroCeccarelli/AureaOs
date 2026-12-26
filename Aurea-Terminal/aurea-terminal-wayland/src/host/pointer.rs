// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer protocol events. Scroll events are grouped per `frame`.

use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::wl_pointer::{self, Axis, ButtonState, WlPointer},
};

use super::{scroll::ScrollAccumulator, state::TerminalWindow};

/// `wl_pointer.frame` exists from this version on.
const FRAME_VERSION: u32 = 5;

pub struct PointerInput {
    device: WlPointer,
    over_window: bool,
    position: (f64, f64),
    scroll: ScrollAccumulator,
}

impl PointerInput {
    pub fn new(device: WlPointer) -> Self {
        Self {
            device,
            over_window: false,
            position: (0.0, 0.0),
            scroll: ScrollAccumulator::default(),
        }
    }

    pub fn release(self) {
        if self.device.version() >= 3 {
            self.device.release();
        }
    }

    fn groups_events(&self) -> bool {
        self.device.version() >= FRAME_VERSION
    }
}

impl TerminalWindow {
    fn pointer_event(&mut self, event: wl_pointer::Event) {
        let Some(pointer) = self.pointer.as_mut() else {
            return;
        };
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                pointer.over_window = surface == self.window.surface;
                if pointer.over_window {
                    pointer.position = (surface_x, surface_y);
                    self.link_cursor.entered(serial);
                    self.view.pointer_moved(surface_x, surface_y);
                }
            }
            wl_pointer::Event::Leave { .. } => {
                if pointer.over_window {
                    self.link_cursor.left();
                    self.view.pointer_left();
                }
                pointer.over_window = false;
            }
            _ if !pointer.over_window => return,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                pointer.position = (surface_x, surface_y);
                self.view.pointer_moved(surface_x, surface_y);
            }
            wl_pointer::Event::Button {
                serial,
                time,
                button,
                state,
            } => {
                self.last_input_serial = Some(serial);
                match state {
                    WEnum::Value(ButtonState::Pressed) => {
                        let (x, y) = pointer.position;
                        self.view.pointer_moved(x, y);
                        self.view.pointer_button(time, button, true);
                    }
                    WEnum::Value(ButtonState::Released) => {
                        self.view.pointer_button(time, button, false);
                    }
                    _ => {}
                }
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(Axis::VerticalScroll),
                value,
                ..
            } => {
                pointer.scroll.push_pixels(value);
                self.flush_scroll_without_frames();
            }
            wl_pointer::Event::AxisValue120 {
                axis: WEnum::Value(Axis::VerticalScroll),
                value120,
            } => pointer.scroll.push_value120(value120),
            wl_pointer::Event::AxisDiscrete {
                axis: WEnum::Value(Axis::VerticalScroll),
                discrete,
            } => {
                pointer.scroll.push_discrete(discrete);
                self.flush_scroll_without_frames();
            }
            wl_pointer::Event::Frame => self.flush_scroll(),
            _ => return,
        }
        let request = self.view.take_request();
        self.apply(request);
        self.link_cursor.sync(self.view.pointer_cursor());
        self.redraw_if_needed();
    }

    /// Compositors older than `wl_pointer` v5 send no frame events.
    fn flush_scroll_without_frames(&mut self) {
        if self
            .pointer
            .as_ref()
            .is_some_and(|pointer| !pointer.groups_events())
        {
            self.flush_scroll();
        }
    }

    fn flush_scroll(&mut self) {
        if let Some(pointer) = self.pointer.as_mut()
            && let Some((pixels, value120)) = pointer.scroll.take()
        {
            self.view.pointer_axis(pixels, value120);
        }
    }
}

impl Dispatch<WlPointer, ()> for TerminalWindow {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.pointer_event(event);
    }
}
