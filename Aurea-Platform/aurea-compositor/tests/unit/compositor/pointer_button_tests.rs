// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/compositor/pointer_button.rs.
use super::is_desktop_context_button;

    #[test]
    fn auxiliary_mouse_buttons_are_not_claimed_by_desktop_context_menus() {
        for button in [0x112, 0x113, 0x114, 0x115, 0x116] {
            assert!(!is_desktop_context_button(button));
        }
    }

    #[test]
    fn primary_and_secondary_buttons_remain_desktop_context_buttons() {
        assert!(is_desktop_context_button(0x110));
        assert!(is_desktop_context_button(0x111));
    }
