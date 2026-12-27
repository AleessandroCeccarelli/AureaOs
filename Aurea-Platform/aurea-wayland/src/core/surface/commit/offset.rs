// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Double-buffered surface-content offset values.

/// Surface-local origin of the pending buffer relative to the previous buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::core) struct SurfaceBufferOffset {
    pub(in crate::core) x: i32,
    pub(in crate::core) y: i32,
}

/// Pending offset update. Absence means no offset request in this commit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::core) struct PendingBufferOffset(Option<SurfaceBufferOffset>);

impl PendingBufferOffset {
    pub(in crate::core) fn set(&mut self, x: i32, y: i32) {
        self.0 = Some(SurfaceBufferOffset { x, y });
    }

    pub(in crate::core) fn take_or(&mut self, current: SurfaceBufferOffset) -> SurfaceBufferOffset {
        self.0.take().unwrap_or(current)
    }
}
