// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Linux evdev key-code to standardized USB HID keyboard usage mapping.

use aurea_desktop_api::input::keyboard::PhysicalKeyIdentity;

/// Maps a Linux evdev keyboard key code to its USB HID Keyboard/Keypad usage.
///
/// The mapping is deliberately limited to usages whose physical meaning is
/// stable in the Linux input-code namespace. Unknown, vendor-specific and
/// non-keyboard controls return None; callers must not infer a physical
/// identity from a translated character or an XKB keysym.
///
/// Consumer Control usages (volume, playback, brightness and similar actions)
/// are not part of HID Usage Page 0x07 and are intentionally excluded.
pub fn physical_key_identity_from_evdev(key_code: u32) -> Option<PhysicalKeyIdentity> {
    let usage = match key_code {
        1 => 0x29,                                   // Escape
        2..=11 => 0x1e + (key_code - 2) as u16,      // 1..0
        12 => 0x2d,                                  // Minus
        13 => 0x2e,                                  // Equal
        14 => 0x2a,                                  // Backspace
        15 => 0x2b,                                  // Tab
        16 => 0x14,                                  // Q
        17 => 0x1a,                                  // W
        18 => 0x08,                                  // E
        19 => 0x15,                                  // R
        20 => 0x17,                                  // T
        21 => 0x1c,                                  // Y
        22 => 0x18,                                  // U
        23 => 0x0c,                                  // I
        24 => 0x12,                                  // O
        25 => 0x13,                                  // P
        26 => 0x2f,                                  // Left bracket
        27 => 0x30,                                  // Right bracket
        28 => 0x28,                                  // Enter
        29 => 0xe0,                                  // Left Control
        30 => 0x04,                                  // A
        31 => 0x16,                                  // S
        32 => 0x07,                                  // D
        33 => 0x09,                                  // F
        34 => 0x0a,                                  // G
        35 => 0x0b,                                  // H
        36 => 0x0d,                                  // J
        37 => 0x0e,                                  // K
        38 => 0x0f,                                  // L
        39 => 0x33,                                  // Semicolon
        40 => 0x34,                                  // Apostrophe
        41 => 0x35,                                  // Grave
        42 => 0xe1,                                  // Left Shift
        43 => 0x31,                                  // Backslash
        44 => 0x1d,                                  // Z
        45 => 0x1b,                                  // X
        46 => 0x06,                                  // C
        47 => 0x19,                                  // V
        48 => 0x05,                                  // B
        49 => 0x11,                                  // N
        50 => 0x10,                                  // M
        51 => 0x36,                                  // Comma
        52 => 0x37,                                  // Period
        53 => 0x38,                                  // Slash
        54 => 0xe5,                                  // Right Shift
        55 => 0x55,                                  // Keypad asterisk
        56 => 0xe2,                                  // Left Alt
        57 => 0x2c,                                  // Space
        58 => 0x39,                                  // Caps Lock
        59..=68 => 0x3a + (key_code - 59) as u16,    // F1..F10
        69 => 0x53,                                  // Num Lock
        70 => 0x47,                                  // Scroll Lock
        71 => 0x5f,                                  // Keypad 7
        72 => 0x60,                                  // Keypad 8
        73 => 0x61,                                  // Keypad 9
        74 => 0x56,                                  // Keypad minus
        75 => 0x5c,                                  // Keypad 4
        76 => 0x5d,                                  // Keypad 5
        77 => 0x5e,                                  // Keypad 6
        78 => 0x57,                                  // Keypad plus
        79 => 0x59,                                  // Keypad 1
        80 => 0x5a,                                  // Keypad 2
        81 => 0x5b,                                  // Keypad 3
        82 => 0x62,                                  // Keypad 0
        83 => 0x63,                                  // Keypad decimal
        86 => 0x32,                                  // Non-US # and ~ / ISO extra key
        87 => 0x44,                                  // F11
        88 => 0x45,                                  // F12
        89 => 0x87,                                  // International 1 (Ro)
        95 => 0x85,                                  // Keypad comma (Japanese layout)
        96 => 0x58,                                  // Keypad Enter
        97 => 0xe4,                                  // Right Control
        98 => 0x54,                                  // Keypad divide
        99 => 0x46,                                  // Print Screen
        100 => 0xe6,                                 // Right Alt
        102 => 0x4a,                                 // Home
        103 => 0x52,                                 // Arrow Up
        104 => 0x4b,                                 // Page Up
        105 => 0x50,                                 // Arrow Left
        106 => 0x4f,                                 // Arrow Right
        107 => 0x4d,                                 // End
        108 => 0x51,                                 // Arrow Down
        109 => 0x4e,                                 // Page Down
        110 => 0x49,                                 // Insert
        111 => 0x4c,                                 // Delete
        117 => 0x67,                                 // Keypad equal
        119 => 0x48,                                 // Pause
        121 => 0x85,                                 // Keypad comma
        122 => 0x90,                                 // Language 1 (Hangul)
        123 => 0x91,                                 // Language 2 (Hanja)
        124 => 0x89,                                 // International 3 (Yen)
        125 => 0xe3,                                 // Left GUI
        126 => 0xe7,                                 // Right GUI
        139 => 0x76,                                 // Menu
        183..=194 => 0x68 + (key_code - 183) as u16, // F13..F24
        _ => return None,
    };

    PhysicalKeyIdentity::new(0x07, usage)
}
