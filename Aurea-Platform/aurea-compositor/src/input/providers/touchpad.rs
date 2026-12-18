// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Normalized touchpad samples, distinct from touchscreen contacts.

/// Touchpad-specific input after libinput decoding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchpadSample {
    PointerMotion { delta_x: f64, delta_y: f64 },
    Button { code: u32, pressed: bool },
    Tap { fingers: u32 },
    Scroll { delta_x: f64, delta_y: f64 },
    Swipe { fingers: u32, delta_x: f64, delta_y: f64 },
    SwipeUpdate { delta_x: f64, delta_y: f64 },
    Pinch { fingers: u32, scale: f64, rotation: f64 },
    PinchUpdate { scale: f64, rotation: f64 },
    Hold { fingers: u32 },
    GestureEnd { cancelled: bool },
}
