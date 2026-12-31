// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_office::{OfficeError, OfficeKind, detect_office, read_docx, read_xlsx};

use crate::support::package;

#[test]
fn packages_are_told_apart_by_their_parts() {
    let word = package(&[("word/document.xml", "<x/>")]);
    let sheet = package(&[("xl/workbook.xml", "<x/>")]);
    let slides = package(&[("ppt/presentation.xml", "<x/>")]);
    assert_eq!(detect_office(&word), Ok(Some(OfficeKind::Word)));
    assert_eq!(detect_office(&sheet), Ok(Some(OfficeKind::Spreadsheet)));
    assert_eq!(detect_office(&slides), Ok(Some(OfficeKind::Presentation)));
}

#[test]
fn a_zip_that_is_not_office_and_plain_data_are_not_office() {
    assert_eq!(detect_office(&package(&[("readme.txt", "hi")])), Ok(None));
    assert_eq!(detect_office(b"just text"), Ok(None));
}

#[test]
fn a_password_protected_office_file_is_reported_as_encrypted() {
    let ole2 = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0, 0];
    assert_eq!(detect_office(&ole2), Err(OfficeError::Encrypted));
    assert_eq!(read_docx(&ole2).unwrap_err(), OfficeError::Encrypted);
    assert_eq!(read_xlsx(&ole2).unwrap_err(), OfficeError::Encrypted);
}

#[test]
fn a_truncated_package_is_corrupt_not_a_panic() {
    let bytes = package(&[("word/document.xml", "<w:document/>")]);
    assert_eq!(
        detect_office(&bytes[..bytes.len() / 2]),
        Err(OfficeError::Corrupt)
    );
}

#[test]
fn reading_the_wrong_kind_is_refused() {
    let word = package(&[("word/document.xml", "<x/>")]);
    assert_eq!(read_xlsx(&word).unwrap_err(), OfficeError::NotThisFormat);
    let sheet = package(&[("xl/workbook.xml", "<x/>")]);
    assert_eq!(read_docx(&sheet).unwrap_err(), OfficeError::NotThisFormat);
}
