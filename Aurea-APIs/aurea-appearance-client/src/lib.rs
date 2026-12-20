// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Appearance Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Application-side `AppearanceProvider`.
//!
//! The system Light/Dark choice reaches applications through the standard
//! XDG Settings portal (`org.freedesktop.appearance`), the same channel GTK,
//! Qt and Flatpak applications already follow. Until the portal answers, the
//! provider reports the default (light) snapshot and switches as soon as a
//! value arrives; it keeps retrying if the bus or the portal is not up yet.

mod portal;
mod provider;
mod translate;

pub use provider::PortalAppearanceProvider;
pub use translate::{contrast_is_high, scheme_from_portal};
