// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Settings page model
// Copyright (C) 2027 Alessandro Ceccarelli

//! Shield protection preferences and effective-state presentation model.

mod manager;
mod session;
pub mod presentation;

pub use manager::{
    ShieldProtectionPageManager, ShieldSettingsPageError, ShieldSettingsPageOperation,
};

pub use session::ShieldProtectionPageSession;
pub use presentation::ShieldProtectionPagePresentation;
