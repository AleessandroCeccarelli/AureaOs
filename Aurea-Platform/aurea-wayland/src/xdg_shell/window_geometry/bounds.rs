// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounding rectangle supplied by the committed wl_surface tree.

/// Combined bounds of the root surface and its committed subsurfaces.
///
/// Coordinates use the root wl_surface's local coordinate space. Construction
/// is intentionally performed by the surface-tree owner, not XDG Shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::xdg_shell) struct SurfaceTreeBounds {
    pub(in crate::xdg_shell) x: i32,
    pub(in crate::xdg_shell) y: i32,
    pub(in crate::xdg_shell) width: u32,
    pub(in crate::xdg_shell) height: u32,
}

impl SurfaceTreeBounds {
    pub(in crate::xdg_shell) fn new(x: i32, y: i32, width: u32, height: u32) -> Option<Self> {
        (width > 0 && height > 0).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub(in crate::xdg_shell) fn intersection(
        self,
        geometry: super::WindowGeometry,
    ) -> Option<super::EffectiveWindowGeometry> {
        let left = i64::from(self.x).max(i64::from(geometry.x));
        let top = i64::from(self.y).max(i64::from(geometry.y));
        let right = (i64::from(self.x) + i64::from(self.width))
            .min(i64::from(geometry.x) + i64::from(geometry.width));
        let bottom = (i64::from(self.y) + i64::from(self.height))
            .min(i64::from(geometry.y) + i64::from(geometry.height));

        if right <= left || bottom <= top {
            return None;
        }

        Some(super::EffectiveWindowGeometry {
            x: left as i32,
            y: top as i32,
            width: (right - left) as u32,
            height: (bottom - top) as u32,
        })
    }

    pub(in crate::xdg_shell) fn as_geometry(self) -> super::EffectiveWindowGeometry {
        super::EffectiveWindowGeometry {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }
}
