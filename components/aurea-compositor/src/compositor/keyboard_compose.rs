// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Small libxkbcommon Compose wrapper for native Shell search fields.
//!
//! This state is deliberately separate from the seat keymap: it is used only
//! while the compositor-owned Emoji Picker captures keyboard input.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    ptr::NonNull,
};

#[link(name = "xkbcommon")]
unsafe extern "C" {
    fn xkb_context_new(flags: u32) -> *mut c_void;
    fn xkb_context_unref(context: *mut c_void);
    fn xkb_compose_table_new_from_locale(
        context: *mut c_void,
        locale: *const c_char,
        flags: u32,
    ) -> *mut c_void;
    fn xkb_compose_table_unref(table: *mut c_void);
    fn xkb_compose_state_new(table: *mut c_void, flags: u32) -> *mut c_void;
    fn xkb_compose_state_unref(state: *mut c_void);
    fn xkb_compose_state_feed(state: *mut c_void, keysym: u32) -> c_int;
    fn xkb_compose_state_get_status(state: *mut c_void) -> c_int;
    fn xkb_compose_state_get_utf8(state: *mut c_void, buffer: *mut c_char, size: usize) -> isize;
    fn xkb_compose_state_reset(state: *mut c_void);
}

const FEED_IGNORED: c_int = 0;
const STATUS_NOTHING: c_int = 0;
const STATUS_COMPOSING: c_int = 1;
const STATUS_COMPOSED: c_int = 2;
const STATUS_CANCELLED: c_int = 3;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ComposeResult {
    Unhandled,
    Pending,
    Composed(String),
    Cancelled,
}

pub(super) struct XkbComposeState {
    context: NonNull<c_void>,
    table: NonNull<c_void>,
    state: NonNull<c_void>,
}

impl XkbComposeState {
    /// Creates a locale-specific Compose table. Failure is non-fatal: callers
    /// retain ordinary Unicode keysym entry as a safe fallback.
    pub(super) fn new() -> Option<Self> {
        let locale = std::env::var("LC_ALL")
            .ok()
            .filter(|value| !value.is_empty())
            .or_else(|| {
                std::env::var("LC_CTYPE")
                    .ok()
                    .filter(|value| !value.is_empty())
            })
            .or_else(|| std::env::var("LANG").ok().filter(|value| !value.is_empty()))
            .unwrap_or_else(|| "C.UTF-8".to_owned());
        let locale = CString::new(locale).ok()?;

        let context = NonNull::new(unsafe { xkb_context_new(0) })?;
        let table_ptr =
            unsafe { xkb_compose_table_new_from_locale(context.as_ptr(), locale.as_ptr(), 0) };
        let Some(table) = NonNull::new(table_ptr) else {
            unsafe { xkb_context_unref(context.as_ptr()) };
            return None;
        };

        let state_ptr = unsafe { xkb_compose_state_new(table.as_ptr(), 0) };
        let Some(state) = NonNull::new(state_ptr) else {
            unsafe {
                xkb_compose_table_unref(table.as_ptr());
                xkb_context_unref(context.as_ptr());
            }
            return None;
        };

        Some(Self {
            context,
            table,
            state,
        })
    }

    /// Resets a pending dead-key sequence without replacing its locale table.
    pub(super) fn reset(&mut self) {
        unsafe { xkb_compose_state_reset(self.state.as_ptr()) };
    }

    /// Feeds one XKB keysym and reports whether a sequence is pending or
    /// has produced composed UTF-8 text.
    pub(super) fn feed(&mut self, keysym: u32) -> ComposeResult {
        let accepted = unsafe { xkb_compose_state_feed(self.state.as_ptr(), keysym) };
        if accepted == FEED_IGNORED {
            return ComposeResult::Unhandled;
        }

        match unsafe { xkb_compose_state_get_status(self.state.as_ptr()) } {
            STATUS_COMPOSING => ComposeResult::Pending,
            STATUS_COMPOSED => {
                let required = unsafe {
                    xkb_compose_state_get_utf8(self.state.as_ptr(), std::ptr::null_mut(), 0)
                };
                let text = if required > 0 {
                    let mut bytes = vec![0_u8; required as usize + 1];
                    let written = unsafe {
                        xkb_compose_state_get_utf8(
                            self.state.as_ptr(),
                            bytes.as_mut_ptr().cast(),
                            bytes.len(),
                        )
                    };
                    if written > 0 {
                        CStr::from_bytes_until_nul(&bytes)
                            .map(|value| value.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };
                unsafe { xkb_compose_state_reset(self.state.as_ptr()) };
                if text.is_empty() {
                    ComposeResult::Unhandled
                } else {
                    ComposeResult::Composed(text)
                }
            }
            STATUS_CANCELLED => {
                unsafe { xkb_compose_state_reset(self.state.as_ptr()) };
                ComposeResult::Cancelled
            }
            STATUS_NOTHING => ComposeResult::Unhandled,
            _ => ComposeResult::Unhandled,
        }
    }
}

impl Drop for XkbComposeState {
    fn drop(&mut self) {
        unsafe {
            xkb_compose_state_unref(self.state.as_ptr());
            xkb_compose_table_unref(self.table.as_ptr());
            xkb_context_unref(self.context.as_ptr());
        }
    }
}
