// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pending and committed damage in their original protocol coordinate spaces.

/// One damage rectangle exactly as supplied by the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) struct DamageRectangle {
    pub(in crate::core) x: i32,
    pub(in crate::core) y: i32,
    pub(in crate::core) width: i32,
    pub(in crate::core) height: i32,
}

/// Coordinate space is retained until commit-time geometry is available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::core) enum SurfaceDamage {
    Surface(DamageRectangle),
    Buffer(DamageRectangle),
}

/// Damage accumulated from requests since the previous surface commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::core) struct PendingSurfaceDamage {
    rectangles: Vec<SurfaceDamage>,
}

impl PendingSurfaceDamage {
    pub(in crate::core) fn add_surface(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.rectangles
            .push(SurfaceDamage::Surface(DamageRectangle {
                x,
                y,
                width,
                height,
            }));
    }

    pub(in crate::core) fn add_buffer(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.rectangles.push(SurfaceDamage::Buffer(DamageRectangle {
            x,
            y,
            width,
            height,
        }));
    }

    pub(in crate::core) fn take(&mut self) -> Vec<SurfaceDamage> {
        std::mem::take(&mut self.rectangles)
    }
}
