// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Settings command API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Dedicated command capability for Shield preference updates.

mod manager;

pub use manager::{
    ShieldSettingsCommandError, ShieldSettingsController, ShieldSettingsReceiver,
    shield_settings_channel,
};
