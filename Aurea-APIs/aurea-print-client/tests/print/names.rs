// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_print_client::valid_printer_name;

#[test]
fn ordinary_queue_names_are_valid() {
    for name in ["office", "HP_LaserJet-2", "Brother.HL-L2350DW", "a"] {
        assert!(valid_printer_name(name), "{name}");
    }
}

#[test]
fn names_that_would_break_the_request_are_refused() {
    for name in [
        "",
        "two words",
        "a/b",
        "a#b",
        "a?b",
        "a%20b",
        "a\\b",
        "a\r\nHost: x",
        "caffè",
        &"x".repeat(128),
    ] {
        assert!(!valid_printer_name(name), "{name:?}");
    }
}
