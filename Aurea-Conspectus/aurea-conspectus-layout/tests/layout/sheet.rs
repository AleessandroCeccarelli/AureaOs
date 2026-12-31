// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::PageSource;
use aurea_conspectus_layout::layout_workbook;
use aurea_conspectus_office::{Cell, CellAlign, Sheet, Workbook, read_csv};

use crate::support::{all_ink, ink, need_fonts, open, page};

fn sheet(name: &str, rows: usize, columns: usize) -> Sheet {
    let mut sheet = Sheet {
        name: name.into(),
        rows: (0..rows)
            .map(|r| {
                (0..columns)
                    .map(|c| Cell {
                        text: format!("{r}.{c}"),
                        align: CellAlign::Left,
                    })
                    .collect()
            })
            .collect(),
        column_widths: vec![8.43; columns],
    };
    sheet.column_widths.resize(columns, 8.43);
    sheet
}

#[test]
fn a_small_sheet_is_one_portrait_page_with_a_grid() {
    let fonts = need_fonts!();
    let book = Workbook {
        sheets: vec![sheet("Dati", 3, 3)],
    };
    let layout = layout_workbook(&book, &fonts, None);
    let pdf = open(&layout);
    assert_eq!(layout.page_count, 1);
    let size = pdf.page_size(0).unwrap();
    assert!(size.width < size.height);
    assert!(all_ink(&page(&pdf, 0)) > 200);
}

#[test]
fn every_sheet_starts_on_its_own_page() {
    let fonts = need_fonts!();
    let book = Workbook {
        sheets: vec![sheet("Uno", 2, 2), sheet("Due", 2, 2)],
    };
    assert_eq!(layout_workbook(&book, &fonts, None).page_count, 2);
}

#[test]
fn a_wide_sheet_turns_landscape_and_a_very_wide_one_continues_on_more_pages() {
    let fonts = need_fonts!();
    let wide = Workbook {
        sheets: vec![sheet("Largo", 2, 11)],
    };
    let layout = layout_workbook(&wide, &fonts, None);
    let size = open(&layout).page_size(0).unwrap();
    assert!(size.width > size.height, "landscape");
    assert_eq!(layout.page_count, 1);

    let huge = Workbook {
        sheets: vec![sheet("Larghissimo", 2, 40)],
    };
    assert!(layout_workbook(&huge, &fonts, None).page_count >= 2);
}

#[test]
fn many_rows_continue_on_more_pages() {
    let fonts = need_fonts!();
    let book = Workbook {
        sheets: vec![sheet("Lungo", 120, 2)],
    };
    assert!(layout_workbook(&book, &fonts, None).page_count >= 3);
}

#[test]
fn right_aligned_numbers_sit_at_the_right_edge_of_their_cell() {
    let fonts = need_fonts!();
    let mut s = sheet("N", 1, 1);
    s.rows[0][0] = Cell {
        text: "99".into(),
        align: CellAlign::Right,
    };
    let book = Workbook { sheets: vec![s] };
    let pdf = open(&layout_workbook(&book, &fonts, None));
    let page = page(&pdf, 0);
    // Column: 8.43 chars = about 50 pt = 67 px, starting at 36 pt = 48 px.
    let row_top = 48 + 32;
    let first_ink = (48 + 6..48 + 67)
        .find(|x| ink(&page, *x, row_top + 4, x + 1, row_top + 18) > 0)
        .expect("text drawn");
    assert!(first_ink > 48 + 30, "text starts at {first_ink}");
}

#[test]
fn text_longer_than_its_cell_is_cut_at_the_cell_edge() {
    let fonts = need_fonts!();
    let mut s = sheet("C", 1, 2);
    s.rows[0][0].text = "MMMMMMMMMMMMMMMMMMMMMMMMMMMMMM".into();
    s.rows[0][1].text = String::new();
    let book = Workbook { sheets: vec![s] };
    let page = page(&open(&layout_workbook(&book, &fonts, None)), 0);
    // First column ends at 48 + 67 px; the second column must stay blank
    // (apart from its grid lines at the edges).
    assert_eq!(ink(&page, 48 + 70, 84, 48 + 130, 98), 0);
}

#[test]
fn csv_goes_through_the_same_path() {
    let fonts = need_fonts!();
    let csv = read_csv(b"a;b\n1;2\n", "t.csv").unwrap();
    let layout = layout_workbook(&Workbook { sheets: vec![csv] }, &fonts, Some("t"));
    assert_eq!(layout.page_count, 1);
}

#[test]
fn an_empty_workbook_gives_one_blank_page() {
    let fonts = need_fonts!();
    let layout = layout_workbook(&Workbook::default(), &fonts, None);
    assert_eq!(layout.page_count, 1);
}
