// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! System Settings, context menu, power confirmation and overview panel snapshots.

use super::*;
mod overview;
mod quick_sliders;
mod quick_tiles;
mod permission_consent;
mod system_settings;

pub(crate) use overview::*;
pub(crate) use permission_consent::*;
pub(crate) use system_settings::*;
