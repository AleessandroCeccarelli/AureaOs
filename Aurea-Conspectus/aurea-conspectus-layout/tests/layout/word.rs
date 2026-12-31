// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::PageSource;
use aurea_conspectus_layout::{Labels, layout_word};
use aurea_conspectus_office::{
    Align, Block, Inline, PageSetup, Paragraph, ParagraphKind, Placeholder, Run, Table,
    WordDocument,
};

use crate::support::{all_ink, ink, labels, need_fonts, open, page};

fn run(text: &str) -> Run {
    Run {
        text: text.into(),
        ..Run::default()
    }
}

fn para(kind: ParagraphKind, text: &str) -> Block {
    Block::Paragraph(Paragraph {
        kind,
        align: Align::Left,
        inlines: vec![Inline::Text(run(text))],
    })
}

fn doc(blocks: Vec<Block>) -> WordDocument {
    WordDocument {
        page: PageSetup::default(),
        blocks,
    }
}

#[test]
fn the_page_has_the_size_and_margins_the_document_asks_for() {
    let fonts = need_fonts!();
    let mut document = doc(vec![para(ParagraphKind::Normal, "Ciao")]);
    document.page = PageSetup {
        width: 612.0,
        height: 792.0,
        margin_top: 36.0,
        margin_right: 72.0,
        margin_bottom: 72.0,
        margin_left: 144.0,
    };
    let layout = layout_word(&document, &fonts, &labels(), None);
    let pdf = open(&layout);
    let size = pdf.page_size(0).unwrap();
    assert_eq!((size.width.round(), size.height.round()), (816.0, 1056.0));
    let page = page(&pdf, 0);
    // Left margin 144 pt = 192 px, top margin 36 pt = 48 px.
    assert_eq!(ink(&page, 0, 0, 190, 1056), 0);
    assert_eq!(ink(&page, 0, 0, 816, 46), 0);
    assert!(ink(&page, 190, 46, 400, 90) > 30);
}

#[test]
fn headings_are_larger_than_body_text() {
    let fonts = need_fonts!();
    let heading = layout_word(
        &doc(vec![para(ParagraphKind::Heading(1), "Titolo")]),
        &fonts,
        &labels(),
        None,
    );
    let body = layout_word(
        &doc(vec![para(ParagraphKind::Normal, "Titolo")]),
        &fonts,
        &labels(),
        None,
    );
    let heading_ink = all_ink(&page(&open(&heading), 0));
    let body_ink = all_ink(&page(&open(&body), 0));
    assert!(heading_ink > body_ink * 2, "{heading_ink} vs {body_ink}");
}

#[test]
fn bold_italic_underline_and_strike_change_the_picture() {
    let fonts = need_fonts!();
    let styled = |run: Run| {
        let document = doc(vec![Block::Paragraph(Paragraph {
            inlines: vec![Inline::Text(run)],
            ..Paragraph::default()
        })]);
        all_ink(&page(
            &open(&layout_word(&document, &fonts, &labels(), None)),
            0,
        ))
    };
    let plain = styled(run("Roma"));
    assert!(
        styled(Run {
            bold: true,
            ..run("Roma")
        }) > plain
    );
    assert_ne!(
        styled(Run {
            italic: true,
            ..run("Roma")
        }),
        plain
    );
    assert!(
        styled(Run {
            underline: true,
            ..run("Roma")
        }) > plain
    );
    assert!(
        styled(Run {
            strike: true,
            ..run("Roma")
        }) > plain
    );
}

#[test]
fn a_page_break_and_a_full_page_both_start_a_new_page() {
    let fonts = need_fonts!();
    let layout = layout_word(
        &doc(vec![
            para(ParagraphKind::Normal, "uno"),
            Block::PageBreak,
            para(ParagraphKind::Normal, "due"),
        ]),
        &fonts,
        &labels(),
        None,
    );
    assert_eq!(layout.page_count, 2);
    let many: Vec<Block> = (0..120)
        .map(|n| para(ParagraphKind::Normal, &format!("paragrafo {n}")))
        .collect();
    let layout = layout_word(&doc(many), &fonts, &labels(), None);
    assert!(layout.page_count >= 3, "{} pages", layout.page_count);
}

#[test]
fn list_items_are_indented_by_level_and_get_a_marker_left_of_their_text() {
    let fonts = need_fonts!();
    let item = |level, ordered| para(ParagraphKind::ListItem { level, ordered }, "voce");
    let layout = layout_word(
        &doc(vec![item(0, true), item(1, false)]),
        &fonts,
        &labels(),
        None,
    );
    let page = page(&open(&layout), 0);
    let leftmost = |y0, y1| (0..page.width()).find(|x| ink(&page, *x, y0, x + 1, y1) > 0);
    // Page margin is 72 pt = 96 px; the first item's text starts at 120 px, so
    // ink between 96 and 118 px can only be its marker.
    assert!(ink(&page, 96, 96, 118, 118) > 0);
    let first = leftmost(96, 118).unwrap();
    let second = leftmost(118, 140).unwrap();
    assert!(second > first, "{first} {second}");
}

#[test]
fn tables_are_drawn_with_borders_and_text() {
    let fonts = need_fonts!();
    let cell = |text: &str| {
        vec![Paragraph {
            inlines: vec![Inline::Text(run(text))],
            ..Paragraph::default()
        }]
    };
    let table = Table {
        rows: vec![vec![cell("A"), cell("B")], vec![cell("C"), cell("D")]],
    };
    let layout = layout_word(&doc(vec![Block::Table(table)]), &fonts, &labels(), None);
    let page = page(&open(&layout), 0);
    // The middle column border, halfway across the 468 pt text width.
    let middle = 96 + (468.0 * 96.0 / 72.0 / 2.0) as u32;
    assert!(ink(&page, middle - 1, 96, middle + 2, 140) > 20);
}

#[test]
fn a_table_with_many_rows_continues_on_the_next_page() {
    let fonts = need_fonts!();
    let rows = (0..90)
        .map(|n| {
            vec![vec![Paragraph {
                inlines: vec![Inline::Text(run(&format!("riga {n}")))],
                ..Paragraph::default()
            }]]
        })
        .collect();
    let layout = layout_word(
        &doc(vec![Block::Table(Table { rows })]),
        &fonts,
        &labels(),
        None,
    );
    assert!(layout.page_count >= 2);
}

#[test]
fn placeholders_show_the_label_the_application_gave() {
    let fonts = need_fonts!();
    let document = doc(vec![Block::Paragraph(Paragraph {
        inlines: vec![Inline::Placeholder(Placeholder::Image)],
        ..Paragraph::default()
    })]);
    let draw = |label: &str| {
        let labels = Labels {
            image: label.into(),
            ..labels()
        };
        page(&open(&layout_word(&document, &fonts, &labels, None)), 0)
            .rgba()
            .to_vec()
    };
    let a = draw("immagine");
    assert_ne!(a, draw("image"));
    assert!(a.chunks(4).any(|px| px[..3] != [255, 255, 255]));
}

#[test]
fn centred_and_right_aligned_paragraphs_move_to_the_right() {
    let fonts = need_fonts!();
    let at = |align| {
        let document = doc(vec![Block::Paragraph(Paragraph {
            align,
            inlines: vec![Inline::Text(run("Roma"))],
            ..Paragraph::default()
        })]);
        let page = page(&open(&layout_word(&document, &fonts, &labels(), None)), 0);
        (0..page.width())
            .find(|x| ink(&page, *x, 0, x + 1, 200) > 0)
            .unwrap()
    };
    let (left, center, right) = (at(Align::Left), at(Align::Center), at(Align::Right));
    assert!(left < center && center < right, "{left} {center} {right}");
}

#[test]
fn an_empty_document_is_one_blank_page() {
    let fonts = need_fonts!();
    let layout = layout_word(&doc(Vec::new()), &fonts, &labels(), None);
    assert_eq!(layout.page_count, 1);
}

/// The rows of the page where `x0..x1` has ink, as (first, last) bands.
fn bands(page: &aurea_conspectus_core::RasterPage, x0: u32, x1: u32) -> Vec<(u32, u32)> {
    let mut found: Vec<(u32, u32)> = Vec::new();
    for y in 0..page.height() {
        if ink(page, x0, y, x1, y + 1) > 0 {
            match found.last_mut() {
                Some(last) if y <= last.1 + 3 => last.1 = y,
                _ => found.push((y, y)),
            }
        }
    }
    found
}

fn marker_pixels(page: &aurea_conspectus_core::RasterPage, band: (u32, u32)) -> Vec<u8> {
    let mut out = Vec::new();
    for y in band.0..=band.1 {
        for x in 96..118u32 {
            let at = ((y * page.width() + x) * 4) as usize;
            out.push(page.rgba()[at]);
        }
    }
    out
}

#[test]
fn a_numbered_list_after_a_bulleted_one_starts_again_at_one() {
    let fonts = need_fonts!();
    let item = |ordered| para(ParagraphKind::ListItem { level: 0, ordered }, "voce");
    let draw =
        |items: Vec<Block>| page(&open(&layout_word(&doc(items), &fonts, &labels(), None)), 0);
    let after_bullet = draw(vec![item(false), item(true)]);
    let numbered = draw(vec![item(true), item(true)]);
    let a = bands(&after_bullet, 96, 118);
    let b = bands(&numbered, 96, 118);
    assert_eq!((a.len(), b.len()), (2, 2));
    // "1." after the bullet equals the "1." of a list that starts numbered, and
    // differs from the "2." that follows it.
    assert_eq!(
        marker_pixels(&after_bullet, a[1]),
        marker_pixels(&numbered, b[0])
    );
    assert_ne!(
        marker_pixels(&numbered, b[0]),
        marker_pixels(&numbered, b[1])
    );
}
