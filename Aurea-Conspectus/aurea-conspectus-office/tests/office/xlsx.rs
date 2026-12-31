// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_office::{CellAlign, OfficeError, read_xlsx};

use crate::support::{package, texts};

const WORKBOOK: &str = r#"<?xml version="1.0"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
 xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
 <sheets>
  <sheet name="Dati" sheetId="1" r:id="rId1"/>
  <sheet name="Nascosto" sheetId="2" state="hidden" r:id="rId2"/>
  <sheet name="Altro" sheetId="3" r:id="rId3"/>
 </sheets></workbook>"#;

const RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Id="rId1" Type="x" Target="worksheets/sheet1.xml"/>
 <Relationship Id="rId2" Type="x" Target="worksheets/sheet2.xml"/>
 <Relationship Id="rId3" Type="x" Target="/xl/worksheets/sheet3.xml"/>
</Relationships>"#;

const STRINGS: &str = r#"<sst><si><t>Nome</t></si><si><r><t>Ros</t></r><r><t>si &amp; figli</t></r></si>
<si><t>Caff</t><rPh><t>PHONETIC</t></rPh></si></sst>"#;

// 0 General, 1 "0.00", 2 "0%", 3 "#,##0", 4 date (id 14), 5 text (49), 6 custom date.
const STYLES: &str = r#"<styleSheet>
 <numFmts count="1"><numFmt numFmtId="164" formatCode="yyyy\-mm\-dd hh:mm"/></numFmts>
 <cellStyleXfs count="1"><xf numFmtId="0"/></cellStyleXfs>
 <cellXfs count="7">
  <xf numFmtId="0"/><xf numFmtId="2"/><xf numFmtId="9"/><xf numFmtId="3"/>
  <xf numFmtId="14"/><xf numFmtId="49"/><xf numFmtId="164"/>
 </cellXfs></styleSheet>"#;

const SHEET1: &str = r#"<worksheet><cols><col min="1" max="2" width="20.5"/></cols><sheetData>
 <row r="1">
  <c r="A1" t="s"><v>0</v></c>
  <c r="B1" t="s"><v>1</v></c>
  <c r="C1" t="s"><v>2</v></c>
 </row>
 <row r="2">
  <c r="A2"><v>3.14159</v></c>
  <c r="B2" s="1"><v>2.675</v></c>
  <c r="C2" s="2"><v>0.256</v></c>
  <c r="D2" s="3"><v>1234567.4</v></c>
 </row>
 <row r="3">
  <c r="A3" s="4"><v>46386</v></c>
  <c r="B3" s="5"><v>007</v></c>
  <c r="C3" s="6"><v>46386.5</v></c>
  <c r="D3"><f>SUM(A2:D2)</f><v>42</v></c>
 </row>
 <row r="5">
  <c r="B5" t="b"><v>1</v></c>
  <c r="C5" t="e"><v>#DIV/0!</v></c>
  <c r="D5" t="inlineStr"><is><t>riga &lt;5&gt;</t></is></c>
  <c r="E5" t="str"><f>A1&amp;"!"</f><v>Nome!</v></c>
 </row>
</sheetData></worksheet>"#;

fn book() -> Vec<u8> {
    package(&[
        ("xl/workbook.xml", WORKBOOK),
        ("xl/_rels/workbook.xml.rels", RELS),
        ("xl/sharedStrings.xml", STRINGS),
        ("xl/styles.xml", STYLES),
        ("xl/worksheets/sheet1.xml", SHEET1),
        ("xl/worksheets/sheet2.xml", "<worksheet/>"),
        (
            "xl/worksheets/sheet3.xml",
            r#"<worksheet><sheetData><row><c t="inlineStr"><is><t>x</t></is></c><c><v>1</v></c></row></sheetData></worksheet>"#,
        ),
    ])
}

#[test]
fn visible_sheets_are_read_in_order_and_hidden_ones_skipped() {
    let book = read_xlsx(&book()).unwrap();
    let names: Vec<&str> = book.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Dati", "Altro"]);
}

#[test]
fn text_comes_from_the_shared_table_without_phonetic_guides() {
    let sheet = &read_xlsx(&book()).unwrap().sheets[0];
    assert_eq!(
        texts(&sheet.rows[0])[..3],
        ["Nome", "Rossi & figli", "Caff"]
    );
}

#[test]
fn numbers_follow_their_format() {
    let sheet = &read_xlsx(&book()).unwrap().sheets[0];
    let row = texts(&sheet.rows[1]);
    assert_eq!(row[0], "3.14159"); // General
    assert_eq!(row[1], "2.68"); // 0.00, half away from zero like Excel
    assert_eq!(row[2], "26%"); // 0%
    assert_eq!(row[3], "1,234,567"); // #,##0
    assert_eq!(sheet.rows[1][0].align, CellAlign::Right);
}

#[test]
fn dates_become_iso_and_text_formatted_numbers_stay_as_typed() {
    let sheet = &read_xlsx(&book()).unwrap().sheets[0];
    let row = texts(&sheet.rows[2]);
    assert_eq!(row[0], "2026-12-30");
    assert_eq!(row[1], "007");
    assert_eq!(row[2], "2026-12-30 12:00:00");
    assert_eq!(sheet.rows[2][1].align, CellAlign::Left);
}

#[test]
fn a_formula_shows_the_result_that_was_stored() {
    let sheet = &read_xlsx(&book()).unwrap().sheets[0];
    assert_eq!(sheet.rows[2][3].text, "42");
}

#[test]
fn booleans_errors_inline_and_formula_strings_are_shown() {
    let sheet = &read_xlsx(&book()).unwrap().sheets[0];
    let row = texts(&sheet.rows[4]);
    assert_eq!(row[1..], ["TRUE", "#DIV/0!", "riga <5>", "Nome!"]);
    assert_eq!(sheet.rows[4][1].align, CellAlign::Center);
}

#[test]
fn missing_rows_become_empty_rows_and_all_rows_are_the_same_length() {
    let sheet = &read_xlsx(&book()).unwrap().sheets[0];
    assert_eq!(sheet.row_count(), 5);
    assert!(sheet.rows[3].iter().all(|cell| cell.is_empty()));
    assert!(
        sheet
            .rows
            .iter()
            .all(|row| row.len() == sheet.column_count())
    );
    assert_eq!(sheet.column_count(), 5);
}

#[test]
fn column_widths_are_kept_and_others_get_the_default() {
    let sheet = &read_xlsx(&book()).unwrap().sheets[0];
    assert_eq!(sheet.column_widths[0], 20.5);
    assert_eq!(sheet.column_widths[1], 20.5);
    assert_eq!(sheet.column_widths[2], 8.43);
}

#[test]
fn cells_without_a_reference_follow_each_other() {
    let sheet = &read_xlsx(&book()).unwrap().sheets[1];
    assert_eq!(texts(&sheet.rows[0]), ["x", "1"]);
}

#[test]
fn the_1904_date_system_is_honoured() {
    let workbook = WORKBOOK.replace("<sheets>", r#"<workbookPr date1904="1"/><sheets>"#);
    let bytes = package(&[
        ("xl/workbook.xml", &workbook),
        ("xl/_rels/workbook.xml.rels", RELS),
        ("xl/styles.xml", STYLES),
        (
            "xl/worksheets/sheet1.xml",
            r#"<worksheet><sheetData><row><c s="4"><v>44924</v></c></row></sheetData></worksheet>"#,
        ),
        ("xl/worksheets/sheet2.xml", "<worksheet/>"),
        ("xl/worksheets/sheet3.xml", "<worksheet/>"),
    ]);
    assert_eq!(
        read_xlsx(&bytes).unwrap().sheets[0].rows[0][0].text,
        "2026-12-30"
    );
}

#[test]
fn excels_1900_leap_year_quirk_matches_what_excel_shows() {
    let sheet_for = |serial: &str| {
        let body = format!(
            r#"<worksheet><sheetData><row><c s="4"><v>{serial}</v></c></row></sheetData></worksheet>"#
        );
        let bytes = package(&[
            ("xl/workbook.xml", WORKBOOK),
            ("xl/_rels/workbook.xml.rels", RELS),
            ("xl/styles.xml", STYLES),
            ("xl/worksheets/sheet1.xml", &body),
            ("xl/worksheets/sheet2.xml", "<worksheet/>"),
            ("xl/worksheets/sheet3.xml", "<worksheet/>"),
        ]);
        read_xlsx(&bytes).unwrap().sheets[0].rows[0][0].text.clone()
    };
    assert_eq!(sheet_for("1"), "1900-01-01");
    assert_eq!(sheet_for("59"), "1900-02-28");
    assert_eq!(sheet_for("60"), "1900-02-29");
    assert_eq!(sheet_for("61"), "1900-03-01");
}

#[test]
fn a_single_cell_at_the_far_corner_is_refused_instead_of_allocating_a_huge_grid() {
    let bytes = package(&[
        ("xl/workbook.xml", WORKBOOK),
        ("xl/_rels/workbook.xml.rels", RELS),
        (
            "xl/worksheets/sheet1.xml",
            r#"<worksheet><sheetData><row r="1048576"><c r="XFD1048576" t="inlineStr"><is><t>x</t></is></c></row></sheetData></worksheet>"#,
        ),
        ("xl/worksheets/sheet2.xml", "<worksheet/>"),
        ("xl/worksheets/sheet3.xml", "<worksheet/>"),
    ]);
    assert_eq!(read_xlsx(&bytes).unwrap_err(), OfficeError::TooLarge);
}

#[test]
fn a_workbook_pointing_at_a_missing_sheet_is_corrupt() {
    let bytes = package(&[
        ("xl/workbook.xml", WORKBOOK),
        ("xl/_rels/workbook.xml.rels", RELS),
    ]);
    assert_eq!(read_xlsx(&bytes).unwrap_err(), OfficeError::Corrupt);
}

#[test]
fn malformed_xml_is_an_error_not_a_panic() {
    let bytes = package(&[
        ("xl/workbook.xml", WORKBOOK),
        ("xl/_rels/workbook.xml.rels", RELS),
        (
            "xl/worksheets/sheet1.xml",
            "<worksheet><sheetData><row><c r=\"A1",
        ),
        ("xl/worksheets/sheet2.xml", "<worksheet/>"),
        ("xl/worksheets/sheet3.xml", "<worksheet/>"),
    ]);
    assert_eq!(read_xlsx(&bytes).unwrap_err(), OfficeError::Corrupt);
}
