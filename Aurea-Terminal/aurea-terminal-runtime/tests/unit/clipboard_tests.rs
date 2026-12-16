// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-runtime/src/clipboard.rs.
use aurea_desktop_api::clipboard::CLIPBOARD_TEXT_MIME_TYPES;

#[test]
fn terminal_text_uses_the_shared_modern_and_legacy_utf8_formats() {
    assert_eq!(
        CLIPBOARD_TEXT_MIME_TYPES,
        [
            "text/plain;charset=utf-8",
            "text/plain;charset=UTF-8",
            "text/plain",
            "UTF8_STRING",
            "TEXT",
        ]
    );
}
