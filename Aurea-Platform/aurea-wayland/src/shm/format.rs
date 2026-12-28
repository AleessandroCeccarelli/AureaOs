// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pixel formats accepted for shared-memory buffers.

use wayland_server::protocol::wl_shm::Format;

/// Formats every Wayland client must be able to use; both are 32-bit
/// little-endian words. More formats are added only with a converter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShmFormat {
    /// 8-bit alpha, red, green, blue; alpha is premultiplied.
    Argb8888,
    /// Like `Argb8888` with the alpha byte ignored.
    Xrgb8888,
}

impl ShmFormat {
    /// Every accepted format, in the order they are advertised.
    pub const ALL: [Self; 2] = [Self::Argb8888, Self::Xrgb8888];

    pub const fn bytes_per_pixel(self) -> u32 {
        4
    }

    pub const fn has_alpha(self) -> bool {
        matches!(self, Self::Argb8888)
    }

    /// The accepted format for a protocol value, if there is one.
    pub fn from_protocol(format: Format) -> Option<Self> {
        match format {
            Format::Argb8888 => Some(Self::Argb8888),
            Format::Xrgb8888 => Some(Self::Xrgb8888),
            _ => None,
        }
    }

    pub const fn to_protocol(self) -> Format {
        match self {
            Self::Argb8888 => Format::Argb8888,
            Self::Xrgb8888 => Format::Xrgb8888,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/shm_format_tests.rs"]
mod tests;
