// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer protocol events. Scroll events are grouped per `frame`.

use aurea_app_window::{App, Event, PointerButton, PointerEvent, ScrollAccumulator};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::wl_pointer::{self, Axis, ButtonState, WlPointer},
};

use crate::host::Host;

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

impl<A: App + 'static> Host<A> {
    fn pointer_event(&mut self, event: wl_pointer::Event) {
        let Some(pointer) = self.pointer.as_mut() else {
            return;
        };
        let delivered = match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x: x,
                surface_y: y,
            } => {
                pointer.over_window = surface == self.window.surface;
                if !pointer.over_window {
                    return;
                }
                pointer.position = (x, y);
                self.cursor.entered(serial);
                Some(PointerEvent::Entered { x, y })
            }
            wl_pointer::Event::Leave { .. } => {
                let was_over = pointer.over_window;
                pointer.over_window = false;
                if !was_over {
                    return;
                }
                self.cursor.left();
                Some(PointerEvent::Left)
            }
            _ if !pointer.over_window => return,
            wl_pointer::Event::Motion {
                surface_x: x,
                surface_y: y,
                ..
            } => {
                pointer.position = (x, y);
                Some(PointerEvent::Moved { x, y })
            }
            wl_pointer::Event::Button {
                serial,
                time,
                button,
                state: WEnum::Value(state),
            } => {
                self.last_input_serial = Some(serial);
                let (x, y) = pointer.position;
                Some(PointerEvent::Button {
                    time_ms: time,
                    button: PointerButton::from_evdev(button),
                    pressed: state == ButtonState::Pressed,
                    x,
                    y,
                })
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(Axis::VerticalScroll),
                value,
                ..
            } => {
                pointer.scroll.push_pixels(value);
                self.flush_scroll_without_frames();
                None
            }
            wl_pointer::Event::AxisValue120 {
                axis: WEnum::Value(Axis::VerticalScroll),
                value120,
            } => {
                pointer.scroll.push_value120(value120);
                None
            }
            wl_pointer::Event::AxisDiscrete {
                axis: WEnum::Value(Axis::VerticalScroll),
                discrete,
            } => {
                pointer.scroll.push_discrete(discrete);
                self.flush_scroll_without_frames();
                None
            }
            wl_pointer::Event::Frame => {
                self.flush_scroll();
                None
            }
            _ => None,
        };
        if let Some(delivered) = delivered {
            self.deliver(Event::Pointer(delivered));
        }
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
            && let Some(delta) = pointer.scroll.take()
        {
            self.deliver(Event::Scroll(delta));
        }
    }
}

impl<A: App + 'static> Dispatch<WlPointer, ()> for Host<A> {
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
