// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Fontconfig Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Refreshes Fontconfig's process-wide configuration before inventory queries.

use crate::FontconfigDiscoveryError;

/// Asks Fontconfig to reload configuration and font directories when its
/// configured rescan interval has elapsed.
///
/// This is deliberately the bounded `FcInitBringUptoDate` operation rather
/// than forcing a full configuration rebuild on every two-second inventory
/// sample. Fontconfig retains control of its own cache and rescan policy.
pub(crate) fn bring_inventory_upto_date() -> Result<(), FontconfigDiscoveryError> {
    // Ensure FcInit has run before asking Fontconfig to inspect its current
    // configuration and rescan state.
    let _fontconfig = fontconfig::Fontconfig::new()
        .ok_or(FontconfigDiscoveryError::RefreshUnavailable)?;

    // Fontconfig's FcBool contract is non-zero for success.
    let updated = unsafe {
        fontconfig_sys::ffi_dispatch!(
            feature = "dlopen",
            fontconfig_sys::statics::LIB,
            FcInitBringUptoDate,
        )
    };
    if updated == 0 {
        return Err(FontconfigDiscoveryError::RefreshUnavailable);
    }
    Ok(())
}
