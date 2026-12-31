// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{PageSource, TextDocument};
use aurea_conspectus_layout::{FontSet, MAX_PAGES, layout_text};

use crate::support::{all_ink, ink, need_fonts, open, page};

fn text(lines: &str) -> TextDocument {
    TextDocument::open(lines.as_bytes()).unwrap()
}

#[test]
fn text_is_drawn_inside_the_margins_of_an_a4_page() {
    let fonts = need_fonts!();
    let layout = layout_text(&text("Hello Conspectus"), &fonts, Some("t"));
    let pdf = open(&layout);
    assert_eq!(layout.page_count, 1);
    assert!(!layout.truncated);
    let size = pdf.page_size(0).unwrap();
    assert_eq!((size.width.round(), size.height.round()), (793.0, 1123.0));
    let page = page(&pdf, 0);
    // 54 pt margin = 72 px: nothing in the margin, something below it.
    assert_eq!(ink(&page, 0, 0, 793, 70), 0);
    assert_eq!(ink(&page, 0, 0, 70, 1123), 0);
    assert!(ink(&page, 72, 72, 400, 100) > 50);
    assert_eq!(ink(&page, 0, 600, 793, 1123), 0);
}

#[test]
fn many_lines_continue_on_more_pages() {
    let fonts = need_fonts!();
    let lines: String = (0..200).map(|n| format!("line {n}\n")).collect();
    let layout = layout_text(&text(&lines), &fonts, None);
    assert!(layout.page_count >= 3, "{} pages", layout.page_count);
    let pdf = open(&layout);
    assert!(all_ink(&page(&pdf, layout.page_count - 1)) > 0);
}

#[test]
fn a_long_line_wraps_and_never_leaves_the_right_margin() {
    let fonts = need_fonts!();
    let long = "word ".repeat(200);
    let layout = layout_text(&text(&long), &fonts, None);
    let pdf = open(&layout);
    let page = page(&pdf, 0);
    assert_eq!(ink(&page, 793 - 70, 0, 793, 1123), 0);
    // It filled several lines, not one.
    assert!(ink(&page, 72, 150, 700, 200) > 0);
}

#[test]
fn an_unbroken_word_longer_than_a_line_is_cut_by_characters() {
    let fonts = need_fonts!();
    let layout = layout_text(&text(&"W".repeat(500)), &fonts, None);
    let page = page(&open(&layout), 0);
    assert_eq!(ink(&page, 793 - 70, 0, 793, 1123), 0);
    assert!(ink(&page, 72, 100, 700, 140) > 0);
}

#[test]
fn characters_the_font_lacks_do_not_break_the_page() {
    let fonts = need_fonts!();
    let layout = layout_text(&text("日本語 ok"), &fonts, None);
    assert_eq!(layout.page_count, 1);
    assert!(all_ink(&page(&open(&layout), 0)) > 0);
}

#[test]
fn the_pdf_embeds_a_font_and_text_that_can_be_copied() {
    let fonts = need_fonts!();
    let layout = layout_text(&text("copy me"), &fonts, Some("Titolo"));
    let bytes = String::from_utf8_lossy(&layout.pdf).into_owned();
    for needle in ["/Identity-H", "/ToUnicode", "/FontFile2", "/Title"] {
        assert!(bytes.contains(needle), "{needle} is missing");
    }
}

#[test]
fn an_empty_document_still_gives_one_blank_page() {
    let fonts = need_fonts!();
    let layout = layout_text(&text("\n"), &fonts, None);
    assert_eq!(layout.page_count, 1);
    assert_eq!(all_ink(&page(&open(&layout), 0)), 0);
}

#[test]
fn a_huge_document_is_cut_at_the_page_limit_and_says_so() {
    let fonts = need_fonts!();
    let lines = "x\n".repeat(MAX_PAGES * 70);
    let layout = layout_text(&text(&lines), &fonts, None);
    assert_eq!(layout.page_count, MAX_PAGES);
    assert!(layout.truncated);
}

#[test]
fn font_sets_refuse_data_that_is_not_a_truetype_font() {
    assert!(FontSet::new(b"not a font".to_vec()).is_none());
    let fonts = need_fonts!();
    let mut fonts = fonts;
    assert!(!fonts.set(aurea_conspectus_layout::Slot::Bold, vec![0; 64]));
}
