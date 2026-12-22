// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned XKB keymap compilation against the installed system data.

use std::{
    ffi::{CString, c_char, c_int},
    ptr::{self, NonNull},
};

use aurea_desktop_api::input::keyboard::KeyboardLayoutId;

#[repr(C)]
struct XkbContext { _private: [u8; 0] }
#[repr(C)]
struct XkbKeymapRaw { _private: [u8; 0] }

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
    fn xkb_keymap_new_from_names(
        context: *mut XkbContext,
        names: *const XkbRuleNames,
        flags: c_int,
    ) -> *mut XkbKeymapRaw;
    fn xkb_keymap_unref(keymap: *mut XkbKeymapRaw);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XkbLayoutError {
    InvalidName,
    ContextUnavailable,
    KeymapUnavailable,
}

/// A compiled keymap owned by AureaOS and backed by the host's XKB data.
///
/// The context is retained for the complete keymap lifetime. The raw XKB
/// handles are private so callers cannot accidentally release or outlive them.
pub struct XkbKeymap {
    context: NonNull<XkbContext>,
    keymap: NonNull<XkbKeymapRaw>,
    layout: KeyboardLayoutId,
}

impl XkbKeymap {
    pub fn layout(&self) -> &KeyboardLayoutId {
        &self.layout
    }

    pub(crate) fn as_ptr(&self) -> *mut XkbKeymapRaw {
        self.keymap.as_ptr()
    }
}

impl Drop for XkbKeymap {
    fn drop(&mut self) {
        // SAFETY: both handles are owned by this object and released once.
        unsafe {
            xkb_keymap_unref(self.keymap.as_ptr());
            xkb_context_unref(self.context.as_ptr());
        }
    }
}

/// Compiles and retains a validated layout/variant from installed XKB data.
pub fn compile_xkb_keymap(layout: &KeyboardLayoutId) -> Result<XkbKeymap, XkbLayoutError> {
    let layout_name = CString::new(layout.layout()).map_err(|_| XkbLayoutError::InvalidName)?;
    let variant_name = CString::new(layout.variant().unwrap_or(""))
        .map_err(|_| XkbLayoutError::InvalidName)?;

    // SAFETY: XKB returns a new owned context reference.
    let context = NonNull::new(unsafe { xkb_context_new(0) })
        .ok_or(XkbLayoutError::ContextUnavailable)?;

    let names = XkbRuleNames {
        rules: ptr::null(),
        model: ptr::null(),
        layout: layout_name.as_ptr(),
        variant: if variant_name.as_bytes().is_empty() {
            ptr::null()
        } else {
            variant_name.as_ptr()
        },
        options: ptr::null(),
    };

    // SAFETY: names and their CString storage remain alive for the call.
    let Some(keymap) = NonNull::new(unsafe {
        xkb_keymap_new_from_names(context.as_ptr(), &names, 0)
    }) else {
        // SAFETY: context is a live owned reference.
        unsafe { xkb_context_unref(context.as_ptr()) };
        return Err(XkbLayoutError::KeymapUnavailable);
    };

    Ok(XkbKeymap {
        context,
        keymap,
        layout: layout.clone(),
    })
}

/// Validates a layout/variant by compiling a temporary keymap from installed XKB data.
///
/// This does not apply the keymap or persist a user preference.
pub fn validate_xkb_layout(layout: &KeyboardLayoutId) -> Result<(), XkbLayoutError> {
    compile_xkb_keymap(layout).map(drop)
}

/// Converts an XKB keysym to its Unicode scalar value.
pub fn keysym_to_unicode(keysym: u32) -> Option<char> {
    // SAFETY: xkb_keysym_to_utf32 is a pure conversion function.
    let codepoint = unsafe { xkb_keysym_to_utf32(keysym) };
    char::from_u32(codepoint).filter(|character| !character.is_control())
}
