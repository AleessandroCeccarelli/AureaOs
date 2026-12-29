// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pending and committed damage in their original protocol coordinate spaces.

/// One damage rectangle exactly as supplied by the client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageRectangle {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Coordinate space is retained until commit-time geometry is available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceDamage {
    Surface(DamageRectangle),
    Buffer(DamageRectangle),
}

/// Maximum damage rectangles accepted between two commits on one surface.
pub(in crate::core) const MAX_PENDING_DAMAGE_RECTANGLES: usize = 16_384;

/// Damage accumulated from requests since the previous surface commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::core) struct PendingSurfaceDamage {
    rectangles: Vec<SurfaceDamage>,
}

impl PendingSurfaceDamage {
    pub(in crate::core) fn add_surface(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> bool {
        self.push(SurfaceDamage::Surface(DamageRectangle {
            x,
            y,
            width,
            height,
        }))
    }

    pub(in crate::core) fn add_buffer(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> bool {
        self.push(SurfaceDamage::Buffer(DamageRectangle {
            x,
            y,
            width,
            height,
        }))
    }

    fn push(&mut self, damage: SurfaceDamage) -> bool {
        if self.rectangles.len() >= MAX_PENDING_DAMAGE_RECTANGLES {
            return false;
        }
        self.rectangles.push(damage);
        true
    }

    pub(in crate::core) fn len(&self) -> usize {
        self.rectangles.len()
    }

    pub(in crate::core) fn take(&mut self) -> Vec<SurfaceDamage> {
        std::mem::take(&mut self.rectangles)
    }
}
