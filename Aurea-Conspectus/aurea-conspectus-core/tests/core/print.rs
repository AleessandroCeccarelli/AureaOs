// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{
    PageRange, PageRangeError, PaperSize, PrintError, PrintScale, PrintSettings,
};

fn ready() -> PrintSettings {
    PrintSettings {
        printer: Some("Office".into()),
        ..PrintSettings::default()
    }
}

#[test]
fn ranges_accept_numbers_spans_and_open_ends() {
    let range = PageRange::parse("1-3, 5, 8-").unwrap();
    assert_eq!(range.pages(9).unwrap(), [0, 1, 2, 4, 7, 8]);
}

#[test]
fn overlapping_and_unordered_ranges_give_each_page_once_in_order() {
    let range = PageRange::parse("5, 1-3, 2-4").unwrap();
    assert_eq!(range.pages(5).unwrap(), [0, 1, 2, 3, 4]);
}

#[test]
fn bad_ranges_say_why() {
    assert_eq!(PageRange::parse("  ").unwrap_err(), PageRangeError::Empty);
    assert_eq!(
        PageRange::parse("a").unwrap_err(),
        PageRangeError::Malformed
    );
    assert_eq!(
        PageRange::parse("1,,2").unwrap_err(),
        PageRangeError::Malformed
    );
    assert_eq!(
        PageRange::parse("0").unwrap_err(),
        PageRangeError::OutOfOrder
    );
    assert_eq!(
        PageRange::parse("4-2").unwrap_err(),
        PageRangeError::OutOfOrder
    );
    let range = PageRange::parse("2-9").unwrap();
    assert_eq!(range.pages(5).unwrap_err(), PageRangeError::BeyondDocument);
}

#[test]
fn empty_range_text_prints_every_page() {
    assert_eq!(ready().validate(3).unwrap(), [0, 1, 2]);
}

#[test]
fn a_printer_is_required() {
    assert_eq!(
        PrintSettings::default().validate(1).unwrap_err(),
        PrintError::NoPrinter
    );
    let blank = PrintSettings {
        printer: Some("  ".into()),
        ..ready()
    };
    assert_eq!(blank.validate(1).unwrap_err(), PrintError::NoPrinter);
}

#[test]
fn copies_and_scale_have_limits() {
    let none = PrintSettings {
        copies: 0,
        ..ready()
    };
    assert_eq!(none.validate(1).unwrap_err(), PrintError::Copies);
    let many = PrintSettings {
        copies: 1000,
        ..ready()
    };
    assert_eq!(many.validate(1).unwrap_err(), PrintError::Copies);
    let small = PrintSettings {
        scale: PrintScale::Percent(9),
        ..ready()
    };
    assert_eq!(small.validate(1).unwrap_err(), PrintError::Scale);
    let fine = PrintSettings {
        scale: PrintScale::Percent(400),
        ..ready()
    };
    assert!(fine.validate(1).is_ok());
}

#[test]
fn a_bad_range_is_reported_through_the_settings() {
    let settings = PrintSettings {
        range_text: "7".into(),
        ..ready()
    };
    assert_eq!(
        settings.validate(3).unwrap_err(),
        PrintError::Range(PageRangeError::BeyondDocument)
    );
}

#[test]
fn paper_sizes_are_in_millimetres() {
    assert_eq!(PaperSize::A4.millimetres(), (210, 297));
    assert_eq!(PaperSize::Letter.millimetres(), (216, 279));
}
