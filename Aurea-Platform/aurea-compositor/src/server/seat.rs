// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland seat, pointer-gesture and cursor-shape protocol delegation.

use crate::AureaCompositor;
use smithay::{
    delegate_cursor_shape, delegate_pointer_gestures, delegate_seat, delegate_tablet_manager,
};

delegate_seat!(AureaCompositor);
delegate_pointer_gestures!(AureaCompositor);
delegate_tablet_manager!(AureaCompositor);
delegate_cursor_shape!(AureaCompositor);
