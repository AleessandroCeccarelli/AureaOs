// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! The Conspectus catalog is complete in every supported language.

use aurea_human_interfaces::localization::{ConspectusText, Locale};

#[test]
fn every_message_has_a_non_empty_text_in_every_supported_language() {
    for id in ConspectusText::ALL {
        for locale in Locale::SUPPORTED {
            assert!(
                !id.resolve(locale).trim().is_empty(),
                "{id:?} in {locale:?}"
            );
        }
    }
}

#[test]
fn the_catalog_lists_each_identifier_once() {
    for (index, id) in ConspectusText::ALL.iter().enumerate() {
        assert!(
            !ConspectusText::ALL[..index].contains(id),
            "{id:?} is listed twice"
        );
    }
}

#[test]
fn the_page_position_keeps_both_placeholders_in_every_language() {
    for locale in Locale::SUPPORTED {
        let text = ConspectusText::PageOf.resolve(locale);
        assert!(
            text.contains("{page}") && text.contains("{count}"),
            "{locale:?}"
        );
    }
}

#[test]
fn languages_differ_where_the_words_do() {
    let italian = ConspectusText::Cancel.resolve(Locale::Italian);
    let english = ConspectusText::Cancel.resolve(Locale::EnglishUnitedStates);
    assert_ne!(italian, english);
    assert_eq!(
        ConspectusText::Cancel.resolve(Locale::EnglishUnitedKingdom),
        english,
        "UK English shares the US wording"
    );
}
