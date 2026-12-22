// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validation of AureaOS keyboard layout selections against installed XKB data.

use std::{
    ffi::{CString, c_char, c_int},
    ptr,
};

use aurea_desktop_api::input::keyboard::KeyboardLayoutId;

#[repr(C)]
struct XkbContext { _private: [u8; 0] }
#[repr(C)]
struct XkbKeymap { _private: [u8; 0] }

#[repr(C)]
struct XkbRuleNames {
    rules: *const c_char,
    model: *const c_char,
    layout: *const c_char,
    variant: *const c_char,
    options: *const c_char,
}

#[link(name = "xkbcommon")]
unsafe extern "C" {
    fn xkb_keysym_to_utf32(keysym: u32) -> u32;
    fn xkb_context_new(flags: c_int) -> *mut XkbContext;
    fn xkb_context_unref(context: *mut XkbContext);
    fn xkb_keymap_new_from_names(context: *mut XkbContext, names: *const XkbRuleNames, flags: c_int) -> *mut XkbKeymap;
    fn xkb_keymap_unref(keymap: *mut XkbKeymap);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XkbLayoutError {
    InvalidName,
    ContextUnavailable,
    KeymapUnavailable,
}

/// Validates a layout/variant by compiling a temporary keymap from installed XKB data.
///
/// This does not apply the keymap or persist a user preference.
pub fn validate_xkb_layout(layout: &KeyboardLayoutId) -> Result<(), XkbLayoutError> {
    let layout_name = CString::new(layout.layout()).map_err(|_| XkbLayoutError::InvalidName)?;
    let variant_name = CString::new(layout.variant().unwrap_or(""))
        .map_err(|_| XkbLayoutError::InvalidName)?;

    // SAFETY: XKB owns this context reference; it is released on every return path.
    let context = unsafe { xkb_context_new(0) };
    if context.is_null() {
        return Err(XkbLayoutError::ContextUnavailable);
    }

    let names = XkbRuleNames {
        rules: ptr::null(),
        model: ptr::null(),
        layout: layout_name.as_ptr(),
        variant: if variant_name.as_bytes().is_empty() { ptr::null() } else { variant_name.as_ptr() },
        options: ptr::null(),
    };

    // SAFETY: names and their strings remain alive throughout the call.
    let keymap = unsafe { xkb_keymap_new_from_names(context, &names, 0) };
    if keymap.is_null() {
        // SAFETY: context is a live reference created above.
        unsafe { xkb_context_unref(context) };
        return Err(XkbLayoutError::KeymapUnavailable);
    }

    // SAFETY: both references were returned by XKB and are released exactly once.
    unsafe {
        xkb_keymap_unref(keymap);
        xkb_context_unref(context);
    }
    Ok(())
}
\n

/// Converts an XKB keysym to its Unicode scalar value.
///
/// XKB remains the authority for legacy and international key symbol
/// conversion; compositor policy consumes only the resulting Unicode value.
pub fn keysym_to_unicode(keysym: u32) -> Option<char> {
    // SAFETY: xkb_keysym_to_utf32 is a pure conversion function with no
    // retained pointers or external state.
    let codepoint = unsafe { xkb_keysym_to_utf32(keysym) };
    char::from_u32(codepoint).filter(|character| !character.is_control())
}
