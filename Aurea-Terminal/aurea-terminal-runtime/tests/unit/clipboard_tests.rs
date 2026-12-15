// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-runtime/src/clipboard.rs.
use super::*;

    #[test]
    fn terminal_text_offer_advertises_modern_and_legacy_utf8_formats() {
        let mime_types = TEXT_MIME_TYPES
            .iter()
            .map(|candidate| ClipboardMimeType::new(*candidate).unwrap())
            .collect::<Vec<_>>();
        let offer = ClipboardWriteOffer::new_classified(
            mime_types,
            ClipboardContentClassification::General,
        )
        .unwrap();

        assert_eq!(offer.mime_types().len(), 3);
        assert_eq!(offer.mime_types()[0].as_str(), "text/plain;charset=utf-8");
        assert_eq!(offer.mime_types()[1].as_str(), "text/plain");
        assert_eq!(offer.mime_types()[2].as_str(), "UTF8_STRING");
    }
