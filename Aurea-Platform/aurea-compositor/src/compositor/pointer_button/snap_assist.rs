// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Snap Assist pointer ownership and selection.

use super::*;

impl AureaCompositor {
    pub(super) fn handle_snap_assist_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
                        let top = (size.height as f32 - panel_height) / 2.0;
                        let sx = panel_width / 256.0;
                        let sy = panel_height / 160.0;
                        let x = (location.x - origin.x as f64) as f32 - left;
                        let y = (location.y - origin.y as f64) as f32 - top;
                        if (168.0 * sx..230.0 * sx).contains(&x)
                            && (58.0 * sy..82.0 * sy).contains(&y)
                        {
                            Some(0_u8)
                        } else if (168.0 * sx..230.0 * sx).contains(&x)
                            && (88.0 * sy..112.0 * sy).contains(&y)
                        {
                            Some(1_u8)
                        } else {
                            None
                        }
                    });
                if let Some(control) = control {
                    let controller = self.tiling_settings.window_management();
        false
    }
}
