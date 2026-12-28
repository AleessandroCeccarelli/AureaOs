// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned XKB keymap compilation against the installed system data.

use std::{
    ffi::{CString, c_char, c_int},
    ptr::{self, NonNull},
};

use aurea_desktop_api::input::keyboard::{
    KeyboardLayoutId, KeyboardModifierState, KeyboardModifiers,
};

const XKB_STATE_MODS_DEPRESSED: u32 = 1 << 0;
const XKB_STATE_MODS_LATCHED: u32 = 1 << 1;
const XKB_STATE_MODS_LOCKED: u32 = 1 << 2;
const XKB_STATE_MODS_EFFECTIVE: u32 = 1 << 3;

#[repr(C)]
struct XkbContext {
    _private: [u8; 0],
}
#[repr(C)]
struct XkbKeymapRaw {
    _private: [u8; 0],
}
#[repr(C)]
struct XkbStateRaw {
    _private: [u8; 0],
}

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
    fn xkb_keymap_mod_get_index(keymap: *mut XkbKeymapRaw, name: *const c_char) -> u32;
    fn xkb_state_new(keymap: *mut XkbKeymapRaw) -> *mut XkbStateRaw;
    fn xkb_state_unref(state: *mut XkbStateRaw);
    fn xkb_state_update_key(state: *mut XkbStateRaw, key: u32, direction: c_int) -> u32;
    fn xkb_state_update_mask(
        state: *mut XkbStateRaw,
        depressed_mods: u32,
        latched_mods: u32,
        locked_mods: u32,
        depressed_layout: u32,
        latched_layout: u32,
        locked_layout: u32,
    ) -> u32;
    fn xkb_state_key_get_one_sym(state: *mut XkbStateRaw, key: u32) -> u32;
    fn xkb_state_key_get_utf8(
        state: *mut XkbStateRaw,
        key: u32,
        buffer: *mut c_char,
        size: usize,
    ) -> c_int;
    fn xkb_state_serialize_mods(state: *mut XkbStateRaw, components: u32) -> u32;
    fn xkb_state_mod_name_is_active(
        state: *mut XkbStateRaw,
        name: *const c_char,
        type_: u32,
    ) -> c_int;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XkbLayoutError {
    InvalidName,
    ContextUnavailable,
    KeymapUnavailable,
    StateUnavailable,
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

    /// Transfers this compiled keymap into a stateful keyboard instance.
    pub fn into_state(self) -> Result<XkbKeyboardState, XkbLayoutError> {
        // SAFETY: the keymap is live and remains owned by the returned state.
        let state = NonNull::new(unsafe { xkb_state_new(self.keymap.as_ptr()) })
            .ok_or(XkbLayoutError::StateUnavailable)?;
        Ok(XkbKeyboardState {
            keymap: self,
            state,
        })
    }
}

/// Direction of a physical key transition in the XKB state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XkbKeyDirection {
    Pressed,
    Released,
}

/// Resulting symbol and modifier snapshot after a physical key transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XkbKeyEvent {
    pub evdev_keycode: u32,
    pub xkb_keycode: u32,
    pub keysym: u32,
    pub text: String,
    pub effective_modifiers: u32,
}

/// Named effective modifier state consumed by AureaOS keyboard policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XkbModifierSnapshot {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub logo: bool,
    pub caps_lock: bool,
    pub num_lock: bool,
    pub scroll_lock: bool,
    /// XKB LevelThree modifier (commonly AltGr / Mod5).
    pub iso_level3_shift: bool,
    /// XKB LevelFive modifier (commonly Mod3).
    pub iso_level5_shift: bool,
}

/// Stateful XKB keyboard owned by AureaOS.
///
/// Input codes use Linux evdev numbering. The Linux-to-XKB +8 translation is
/// performed exactly once at this boundary. Callers must dispatch each
/// physical transition once and in device order.
pub struct XkbKeyboardState {
    keymap: XkbKeymap,
    state: NonNull<XkbStateRaw>,
}

impl XkbKeyboardState {
    pub fn layout(&self) -> &KeyboardLayoutId {
        self.keymap.layout()
    }

    pub fn update_key(
        &mut self,
        evdev_keycode: u32,
        direction: XkbKeyDirection,
    ) -> Option<XkbKeyEvent> {
        let xkb_keycode = evdev_keycode.checked_add(8)?;
        let direction = match direction {
            XkbKeyDirection::Released => 0,
            XkbKeyDirection::Pressed => 1,
        };

        // SAFETY: state and keymap are retained by self; xkb_keycode is a
        // translated Linux evdev keycode and the API accepts out-of-range keys.
        unsafe {
            xkb_state_update_key(self.state.as_ptr(), xkb_keycode, direction);
        }
        let keysym = unsafe { xkb_state_key_get_one_sym(self.state.as_ptr(), xkb_keycode) };
        let required =
            unsafe { xkb_state_key_get_utf8(self.state.as_ptr(), xkb_keycode, ptr::null_mut(), 0) };
        let text = if required > 0 {
            let mut buffer = vec![0_u8; required as usize + 1];
            // SAFETY: buffer is writable and its capacity includes the NUL byte.
            let written = unsafe {
                xkb_state_key_get_utf8(
                    self.state.as_ptr(),
                    xkb_keycode,
                    buffer.as_mut_ptr().cast(),
                    buffer.len(),
                )
            };
            if written > 0 {
                String::from_utf8(buffer[..written as usize].to_vec()).ok()?
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        let effective_modifiers =
            unsafe { xkb_state_serialize_mods(self.state.as_ptr(), XKB_STATE_MODS_EFFECTIVE) };

        Some(XkbKeyEvent {
            evdev_keycode,
            xkb_keycode,
            keysym,
            text,
            effective_modifiers,
        })
    }

    /// Captures the conventional locked modifiers so they can survive a keymap rebuild.
    pub fn locked_modifier_snapshot(&self) -> XkbModifierSnapshot {
        XkbModifierSnapshot {
            caps_lock: self.modifier_active_in_component("Lock", 1 << 2),
            num_lock: self.modifier_active_in_component("Mod2", 1 << 2),
            scroll_lock: self.modifier_active_in_component("ScrollLock", 1 << 2),
            ..XkbModifierSnapshot::default()
        }
    }

    fn modifier_active_in_component(&self, name: &str, component: u32) -> bool {
        let Ok(name) = CString::new(name) else {
            return false;
        };
        unsafe { xkb_state_mod_name_is_active(self.state.as_ptr(), name.as_ptr(), component) > 0 }
    }

    /// Restores Caps Lock and Num Lock as locked modifiers in this keymap.
    pub fn restore_locked_modifiers(&mut self, snapshot: XkbModifierSnapshot) {
        let caps_name = CString::new("Lock").expect("static modifier name");
        let num_name = CString::new("Mod2").expect("static modifier name");
        let scroll_name = CString::new("ScrollLock").expect("static modifier name");
        let mut locked = 0_u32;
        unsafe {
            if snapshot.caps_lock {
                let index =
                    xkb_keymap_mod_get_index(self.keymap.keymap.as_ptr(), caps_name.as_ptr());
                if index < u32::BITS {
                    locked |= 1_u32 << index;
                }
            }
            if snapshot.num_lock {
                let index =
                    xkb_keymap_mod_get_index(self.keymap.keymap.as_ptr(), num_name.as_ptr());
                if index < u32::BITS {
                    locked |= 1_u32 << index;
                }
            }
            if snapshot.scroll_lock {
                let index =
                    xkb_keymap_mod_get_index(self.keymap.keymap.as_ptr(), scroll_name.as_ptr());
                if index < u32::BITS {
                    locked |= 1_u32 << index;
                }
            }
            xkb_state_update_mask(self.state.as_ptr(), 0, 0, locked, 0, 0, 0);
        }
    }

    /// Reads the symbol and text for a key using the current shared modifier state
    /// without changing the XKB state machine. Used for repeats and suppressed
    /// physical transitions that do not create a new logical seat transition.
    pub fn key_event(&self, evdev_keycode: u32) -> Option<XkbKeyEvent> {
        let xkb_keycode = evdev_keycode.checked_add(8)?;
        let keysym = unsafe { xkb_state_key_get_one_sym(self.state.as_ptr(), xkb_keycode) };
        let required =
            unsafe { xkb_state_key_get_utf8(self.state.as_ptr(), xkb_keycode, ptr::null_mut(), 0) };
        let text = if required > 0 {
            let mut buffer = vec![0_u8; required as usize + 1];
            let written = unsafe {
                xkb_state_key_get_utf8(
                    self.state.as_ptr(),
                    xkb_keycode,
                    buffer.as_mut_ptr().cast(),
                    buffer.len(),
                )
            };
            if written > 0 {
                String::from_utf8(buffer[..written as usize].to_vec()).ok()?
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        let effective_modifiers =
            unsafe { xkb_state_serialize_mods(self.state.as_ptr(), XKB_STATE_MODS_EFFECTIVE) };
        Some(XkbKeyEvent {
            evdev_keycode,
            xkb_keycode,
            keysym,
            text,
            effective_modifiers,
        })
    }

    /// Returns whether a named effective modifier is active.
    ///
    /// The name is resolved by XKB against the currently compiled keymap,
    /// so the result remains correct for layouts with different modifier maps.
    pub fn modifier_active(&self, name: &str) -> bool {
        self.modifier_active_in_component(name, XKB_STATE_MODS_EFFECTIVE)
    }

    /// Captures the conventional modifier names for one XKB state component.
    fn modifier_snapshot_for_component(&self, component: u32) -> XkbModifierSnapshot {
        let active = |name: &str| self.modifier_active_in_component(name, component);
        XkbModifierSnapshot {
            shift: active("Shift"),
            control: active("Control"),
            alt: active("Mod1"),
            logo: active("Mod4"),
            caps_lock: active("Lock"),
            num_lock: active("Mod2"),
            scroll_lock: active("ScrollLock"),
            // Resolve virtual modifiers by semantic name, not a physical Mod index.
            iso_level3_shift: active("LevelThree"),
            iso_level5_shift: active("LevelFive"),
        }
    }

    /// Returns depressed, latched, locked and effective semantic modifiers.
    /// Each component is queried independently from the active XKB state.
    pub fn semantic_modifier_state(&self) -> KeyboardModifierState {
        let convert = |snapshot: XkbModifierSnapshot, component: u32| KeyboardModifiers {
            shift: snapshot.shift,
            control: snapshot.control,
            alt: snapshot.alt,
            logo: snapshot.logo,
            level3: snapshot.iso_level3_shift,
            level5: snapshot.iso_level5_shift,
            caps_lock: snapshot.caps_lock,
            num_lock: snapshot.num_lock,
            scroll_lock: self.modifier_active_in_component("ScrollLock", component),
        };
        KeyboardModifierState {
            depressed: convert(
                self.modifier_snapshot_for_component(XKB_STATE_MODS_DEPRESSED),
                XKB_STATE_MODS_DEPRESSED,
            ),
            latched: convert(
                self.modifier_snapshot_for_component(XKB_STATE_MODS_LATCHED),
                XKB_STATE_MODS_LATCHED,
            ),
            locked: convert(
                self.modifier_snapshot_for_component(XKB_STATE_MODS_LOCKED),
                XKB_STATE_MODS_LOCKED,
            ),
            effective: convert(
                self.modifier_snapshot_for_component(XKB_STATE_MODS_EFFECTIVE),
                XKB_STATE_MODS_EFFECTIVE,
            ),
        }
    }

    /// Captures the conventional effective modifier names used by desktop shortcuts.
    pub fn modifier_snapshot(&self) -> XkbModifierSnapshot {
        self.modifier_snapshot_for_component(XKB_STATE_MODS_EFFECTIVE)
    }

    pub fn effective_modifiers(&self) -> u32 {
        // SAFETY: state is a live XKB state owned by self.
        unsafe { xkb_state_serialize_mods(self.state.as_ptr(), XKB_STATE_MODS_EFFECTIVE) }
    }
}

impl Drop for XkbKeyboardState {
    fn drop(&mut self) {
        // SAFETY: state is released before its owned keymap/context.
        unsafe { xkb_state_unref(self.state.as_ptr()) };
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
    let variant_name =
        CString::new(layout.variant().unwrap_or("")).map_err(|_| XkbLayoutError::InvalidName)?;

    // SAFETY: XKB returns a new owned context reference.
    let context =
        NonNull::new(unsafe { xkb_context_new(0) }).ok_or(XkbLayoutError::ContextUnavailable)?;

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
    let Some(keymap) =
        NonNull::new(unsafe { xkb_keymap_new_from_names(context.as_ptr(), &names, 0) })
    else {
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
