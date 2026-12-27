// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated XDG anchor and gravity values.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::xdg_shell) enum PositionerAnchor {
    #[default]
    None,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    BottomLeft,
    TopRight,
    BottomRight,
}

impl TryFrom<u32> for PositionerAnchor {
    type Error = ();

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Top),
            2 => Ok(Self::Bottom),
            3 => Ok(Self::Left),
            4 => Ok(Self::Right),
            5 => Ok(Self::TopLeft),
            6 => Ok(Self::BottomLeft),
            7 => Ok(Self::TopRight),
            8 => Ok(Self::BottomRight),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::xdg_shell) enum PositionerGravity {
    #[default]
    None,
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    BottomLeft,
    TopRight,
    BottomRight,
}

impl TryFrom<u32> for PositionerGravity {
    type Error = ();

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Top),
            2 => Ok(Self::Bottom),
            3 => Ok(Self::Left),
            4 => Ok(Self::Right),
            5 => Ok(Self::TopLeft),
            6 => Ok(Self::BottomLeft),
            7 => Ok(Self::TopRight),
            8 => Ok(Self::BottomRight),
            _ => Err(()),
        }
    }
}
