// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! System Settings, context menu, power confirmation and overview panel snapshots.

use super::*;
mod overview;
mod permission_consent;
mod system_settings;

pub(super) use overview::*;
pub(super) use permission_consent::*;
pub(super) use system_settings::*;
