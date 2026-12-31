// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

/// Largest column Excel has (`XFD`).
pub(super) const MAX_COLUMNS: usize = 16_384;
/// Largest row Excel has.
pub(super) const MAX_ROWS: usize = 1_048_576;

/// Splits `B12` into (row 11, column 1), both 0-based.
pub(super) fn parse(reference: &str) -> Option<(usize, usize)> {
    let letters = reference
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .count();
    if letters == 0 || letters > 3 {
        return None;
    }
    let mut column = 0usize;
    for byte in reference.as_bytes()[..letters].iter() {
        column = column * 26 + usize::from(byte.to_ascii_uppercase() - b'A' + 1);
    }
    let row: usize = reference[letters..].parse().ok()?;
    if column == 0 || column > MAX_COLUMNS || row == 0 || row > MAX_ROWS {
        return None;
    }
    Some((row - 1, column - 1))
}
