// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_office::{CellAlign, OfficeError, read_csv};

use crate::support::texts;

#[test]
fn comma_semicolon_tab_and_bar_are_guessed() {
    for delimiter in [',', ';', '\t', '|'] {
        let text = format!("a{d}b{d}c\n1{d}2{d}3\n", d = delimiter);
        let sheet = read_csv(text.as_bytes(), "t").unwrap();
        assert_eq!(sheet.row_count(), 2, "delimiter {delimiter:?}");
        assert_eq!(texts(&sheet.rows[1]), ["1", "2", "3"]);
    }
}

#[test]
fn quotes_hold_delimiters_doubled_quotes_and_line_breaks() {
    let sheet = read_csv(
        b"name,note\n\"Rossi, Mario\",\"he said \"\"hi\"\"\nthen left\"\n",
        "t",
    )
    .unwrap();
    assert_eq!(sheet.row_count(), 2);
    assert_eq!(sheet.rows[1][0].text, "Rossi, Mario");
    assert_eq!(sheet.rows[1][1].text, "he said \"hi\"\nthen left");
}

#[test]
fn every_line_ending_works_and_a_final_one_adds_no_row() {
    let sheet = read_csv(b"a,b\r\nc,d\re,f\n", "t").unwrap();
    assert_eq!(sheet.row_count(), 3);
    assert_eq!(texts(&sheet.rows[2]), ["e", "f"]);
}

#[test]
fn short_rows_are_padded_so_the_sheet_is_rectangular() {
    let sheet = read_csv(b"a,b,c\n1\n", "t").unwrap();
    assert_eq!(sheet.column_count(), 3);
    assert_eq!(texts(&sheet.rows[1]), ["1", "", ""]);
    assert_eq!(sheet.column_widths.len(), 3);
}

#[test]
fn a_bom_is_dropped_and_latin1_is_read() {
    let sheet = read_csv(b"\xEF\xBB\xBFx,y\n", "t").unwrap();
    assert_eq!(sheet.rows[0][0].text, "x");
    let sheet = read_csv(b"caff\xE8,t\xE9\n", "t").unwrap();
    assert_eq!(texts(&sheet.rows[0]), ["caffè", "té"]);
}

#[test]
fn numbers_align_right_and_text_left() {
    let sheet = read_csv(b"x,12.5,-3\n", "t").unwrap();
    assert_eq!(sheet.rows[0][0].align, CellAlign::Left);
    assert_eq!(sheet.rows[0][1].align, CellAlign::Right);
    assert_eq!(sheet.rows[0][2].align, CellAlign::Right);
}

#[test]
fn blank_lines_stay_as_empty_rows_and_binary_data_is_refused() {
    let sheet = read_csv(b"a\n\nb\n", "t").unwrap();
    assert_eq!(sheet.row_count(), 3);
    assert_eq!(sheet.rows[1][0].text, "");
    assert_eq!(
        read_csv(b"a\0b", "t").unwrap_err(),
        OfficeError::NotThisFormat
    );
}

#[test]
fn the_sheet_keeps_the_given_name() {
    assert_eq!(read_csv(b"a", "Dati").unwrap().name, "Dati");
}
