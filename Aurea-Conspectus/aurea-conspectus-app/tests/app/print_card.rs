// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::{KeyEvent, Keysym, Modifiers};
use aurea_conspectus_app::{Field, PrintAction, PrintCard};
use aurea_human_interfaces::localization::{ConspectusText, Locale};
use aurea_print_client::{Connection, Orientation, Printer, PrinterState, Scale, Sides};
use aurea_ui_paint::Rect;

pub fn printer(name: &str, ready: bool, default: bool) -> Printer {
    Printer {
        name: name.to_owned(),
        description: format!("Stampante {name}"),
        location: String::new(),
        state: PrinterState::Idle,
        accepting_jobs: ready,
        connection: Connection::Local,
        offline: false,
        is_default: default,
        color: true,
        two_sided: true,
        media: Vec::new(),
    }
}

fn key(keysym: Keysym, text: Option<&str>) -> KeyEvent {
    KeyEvent {
        keysym,
        text: text.map(str::to_owned),
        modifiers: Modifiers::default(),
        repeat: false,
    }
}

fn type_text(card: &mut PrintCard, text: &str) {
    for character in text.chars() {
        let text = character.to_string();
        card.key(&key(Keysym::from_char(character), Some(&text)));
    }
}

fn three() -> PrintCard {
    PrintCard::new(
        &[
            printer("a", true, false),
            printer("b", false, false),
            printer("c", true, true),
        ],
        Locale::Italian,
    )
}

#[test]
fn the_default_ready_printer_starts_selected() {
    assert_eq!(three().selected_name(), Some("c"));
}

#[test]
fn without_a_default_the_first_ready_printer_is_chosen() {
    let card = PrintCard::new(
        &[printer("x", false, false), printer("y", true, false)],
        Locale::Italian,
    );
    assert_eq!(card.selected_name(), Some("y"));
}

#[test]
fn arrows_skip_printers_that_do_not_accept_jobs() {
    let mut card = three();
    assert_eq!(card.key(&key(Keysym::Up, None)), PrintAction::Changed);
    assert_eq!(card.selected_name(), Some("a"), "b is skipped");
    assert_eq!(card.key(&key(Keysym::Up, None)), PrintAction::Nothing);
    card.key(&key(Keysym::Down, None));
    assert_eq!(card.selected_name(), Some("c"));
    assert_eq!(card.key(&key(Keysym::Down, None)), PrintAction::Nothing);
}

#[test]
fn copies_stay_between_one_and_999() {
    let mut card = three();
    card.key(&key(Keysym::Tab, None));
    assert_eq!(card.focus(), Field::Copies);
    assert_eq!(card.key(&key(Keysym::Down, None)), PrintAction::Nothing);
    assert_eq!(card.copies(), 1);
    for _ in 0..1200 {
        card.key(&key(Keysym::Up, None));
    }
    assert_eq!(card.copies(), 999);
}

#[test]
fn tab_walks_the_controls_and_shift_tab_walks_back() {
    let mut card = three();
    let mut seen = vec![card.focus()];
    for _ in 0..6 {
        card.key(&key(Keysym::Tab, None));
        seen.push(card.focus());
    }
    assert_eq!(
        seen,
        [
            Field::Printers,
            Field::Copies,
            Field::Range,
            Field::Paper,
            Field::TwoSided,
            Field::Landscape,
            Field::Printers
        ]
    );
    card.key(&key(Keysym::ISO_Left_Tab, None));
    assert_eq!(card.focus(), Field::Landscape);
}

#[test]
fn enter_prints_and_escape_cancels_but_an_offline_card_cannot_print() {
    let mut card = three();
    assert_eq!(card.key(&key(Keysym::Return, None)), PrintAction::Print);
    assert_eq!(card.key(&key(Keysym::Escape, None)), PrintAction::Cancel);
    let mut offline = PrintCard::offline();
    assert_eq!(
        offline.key(&key(Keysym::Return, None)),
        PrintAction::Nothing
    );
    assert_eq!(offline.error(), Some(ConspectusText::PrintUnavailable));
    assert_eq!(offline.key(&key(Keysym::Escape, None)), PrintAction::Cancel);
}

#[test]
fn the_page_range_accepts_only_digits_commas_dashes_and_spaces() {
    let mut card = three();
    card.key(&key(Keysym::Tab, None));
    card.key(&key(Keysym::Tab, None));
    assert_eq!(card.focus(), Field::Range);
    type_text(&mut card, "1-3, x5!");
    let request = card.request("doc", 10).unwrap();
    assert_eq!(request.page_ranges, [(1, 3), (5, 5)]);
    // Remove "5", the space and the comma.
    for _ in 0..3 {
        card.key(&key(Keysym::BackSpace, None));
    }
    let request = card.request("doc", 10).unwrap();
    assert_eq!(request.page_ranges, [(1, 3)]);
}

#[test]
fn every_page_is_no_range_at_all() {
    let card = three();
    let request = card.request("doc", 7).unwrap();
    assert!(request.page_ranges.is_empty());
    assert_eq!(request.printer, "c");
    assert_eq!(request.copies, 1);
    assert_eq!(request.sides, Sides::OneSided);
    assert_eq!(request.orientation, Orientation::Portrait);
    assert_eq!(request.scale, Scale::Fit);
}

#[test]
fn two_sided_binds_on_the_edge_that_suits_the_orientation() {
    let mut card = three();
    for _ in 0..4 {
        card.key(&key(Keysym::Tab, None));
    }
    card.key(&key(Keysym::space, Some(" ")));
    assert_eq!(card.request("d", 2).unwrap().sides, Sides::TwoSidedLongEdge);
    card.key(&key(Keysym::Tab, None));
    card.key(&key(Keysym::space, Some(" ")));
    let request = card.request("d", 2).unwrap();
    assert_eq!(request.orientation, Orientation::Landscape);
    assert_eq!(request.sides, Sides::TwoSidedShortEdge);
}

#[test]
fn unordered_and_repeated_pages_are_sent_sorted_and_merged() {
    let mut card = three();
    card.key(&key(Keysym::Tab, None));
    card.key(&key(Keysym::Tab, None));
    type_text(&mut card, "5, 1-2, 2-3");
    assert_eq!(card.request("d", 10).unwrap().page_ranges, [(1, 3), (5, 5)]);
}

#[test]
fn bad_choices_come_back_as_messages_not_requests() {
    let none = PrintCard::new(&[], Locale::Italian);
    assert_eq!(
        none.request("d", 3).unwrap_err(),
        ConspectusText::PrintChoosePrinter
    );
    let mut card = three();
    card.key(&key(Keysym::Tab, None));
    card.key(&key(Keysym::Tab, None));
    type_text(&mut card, "9");
    assert_eq!(
        card.request("d", 3).unwrap_err(),
        ConspectusText::PrintBadRange
    );
}

#[test]
fn both_buttons_can_be_clicked_and_the_card_ignores_the_outside() {
    let area = Rect::new(0.0, 40.0, 900.0, 700.0);
    assert_eq!(three().click(area, 1.0, 50.0), PrintAction::Nothing);
    let mut found = (false, false);
    for row in 0..60 {
        for column in 0..75 {
            let (x, y) = (column as f32 * 12.0, 40.0 + row as f32 * 12.0);
            match three().click(area, x, y) {
                PrintAction::Print => found.0 = true,
                PrintAction::Cancel => found.1 = true,
                _ => {}
            }
        }
    }
    assert!(found.0 && found.1, "Print and Cancel are both reachable");
}

#[test]
fn network_printers_are_marked_and_unreachable_ones_cannot_be_chosen() {
    let mut network = printer("hall", true, false);
    network.connection = Connection::Network;
    let mut gone = printer("attic", true, true);
    gone.connection = Connection::Network;
    gone.offline = true;

    let card = PrintCard::new(&[gone.clone(), network.clone()], Locale::Italian);
    // The default printer is unreachable, so the reachable one is chosen.
    assert_eq!(card.selected_name(), Some("hall"));
    let labels = card.printer_labels();
    assert_eq!(
        labels[0],
        format!(
            "Stampante attic · {}",
            ConspectusText::PrintOffline.resolve(Locale::Italian)
        )
    );
    assert_eq!(
        labels[1],
        format!(
            "Stampante hall · {}",
            ConspectusText::PrintNetwork.resolve(Locale::Italian)
        )
    );

    let english = PrintCard::new(&[network], Locale::EnglishUnitedStates);
    assert!(english.printer_labels()[0].ends_with("network"));
}

fn with_paper(name: &str, media: &[&str]) -> Printer {
    let mut printer = printer(name, true, false);
    printer.media = media.iter().map(|m| (*m).to_owned()).collect();
    printer
}

fn tab_to_paper(card: &mut PrintCard) {
    while card.focus() != Field::Paper {
        card.key(&key(Keysym::Tab, None));
    }
}

#[test]
fn the_paper_is_the_printers_own_until_a_size_is_chosen() {
    let card = PrintCard::new(&[with_paper("p", &["iso_a4_210x297mm"])], Locale::Italian);
    assert_eq!(card.paper(), None);
    let request = card.request("doc", 3).unwrap();
    assert_eq!(request.media, None);
}

#[test]
fn only_the_sizes_the_printer_lists_can_be_chosen_and_they_are_sent() {
    let mut card = PrintCard::new(
        &[with_paper(
            "p",
            &["iso_a4_210x297mm", "na_letter_8.5x11in", "iso_a3_297x420mm"],
        )],
        Locale::Italian,
    );
    tab_to_paper(&mut card);
    card.key(&key(Keysym::Down, None));
    assert_eq!(card.paper(), Some("A4"));
    assert_eq!(
        card.request("doc", 1).unwrap().media.as_deref(),
        Some("iso_a4_210x297mm")
    );
    card.key(&key(Keysym::Down, None));
    assert_eq!(card.paper(), Some("A3"));
    card.key(&key(Keysym::Down, None));
    assert_eq!(card.paper(), Some("Letter"));
    assert_eq!(
        card.request("doc", 1).unwrap().media.as_deref(),
        Some("na_letter_8.5x11in")
    );
    // A5 is not listed: after Letter the choice wraps to "printer's own".
    card.key(&key(Keysym::Down, None));
    assert_eq!(card.paper(), None);
    card.key(&key(Keysym::Up, None));
    assert_eq!(card.paper(), Some("Letter"));
}

#[test]
fn a_printer_that_lists_no_sizes_offers_no_choice() {
    let mut card = PrintCard::new(&[printer("p", true, false)], Locale::Italian);
    tab_to_paper(&mut card);
    assert_eq!(card.key(&key(Keysym::Down, None)), PrintAction::Nothing);
    assert_eq!(card.paper(), None);
}

#[test]
fn changing_printer_drops_a_size_the_new_one_does_not_have() {
    let mut card = PrintCard::new(
        &[
            with_paper("a", &["na_letter_8.5x11in"]),
            with_paper("b", &["iso_a4_210x297mm"]),
        ],
        Locale::Italian,
    );
    tab_to_paper(&mut card);
    card.key(&key(Keysym::Down, None));
    assert_eq!(card.paper(), Some("Letter"));
    while card.focus() != Field::Printers {
        card.key(&key(Keysym::Tab, None));
    }
    card.key(&key(Keysym::Down, None));
    assert_eq!(card.selected_name(), Some("b"));
    assert_eq!(card.paper(), None);
}
