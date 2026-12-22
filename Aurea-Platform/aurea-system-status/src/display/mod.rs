// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display backlight: the backend contract, the sysfs reader and the logind
//! writer.

mod backlight;

pub use backlight::{
    BacklightDevice, BacklightWriter, BrightnessBackend, BrightnessError, BrightnessState,
    LogindBacklightWriter, SysfsBacklight, percent_to_raw, raw_to_percent,
};
