// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_app::{Outcome, open, open_bytes, open_with_password};
use aurea_human_interfaces::localization::ConspectusText;

use crate::pdf_support::{converter, red_left_half};

const LOCKED: &[u8] = include_bytes!("fixtures/locked-aes256.pdf");

fn failed(outcome: Outcome) -> ConspectusText {
    match outcome {
        Outcome::Failed { text, .. } => text,
        _ => panic!("expected a failure"),
    }
}

#[test]
fn a_pdf_opens_with_the_size_of_every_page() {
    let Outcome::Opened(opened) =
        open_bytes("a.pdf".into(), red_left_half(3, 600, 800), &converter())
    else {
        panic!("should open");
    };
    assert_eq!(opened.name, "a.pdf");
    assert_eq!(opened.sizes.len(), 3);
    assert_eq!(opened.source.page_count(), 3);
}

#[test]
fn a_protected_pdf_asks_for_the_password_then_opens() {
    let Outcome::NeedsPassword { name, bytes, wrong } =
        open_bytes("l.pdf".into(), LOCKED.to_vec(), &converter())
    else {
        panic!("should ask for the password");
    };
    assert!(!wrong);
    let Outcome::NeedsPassword { name, bytes, wrong } = open_with_password(name, bytes, "no")
    else {
        panic!("a wrong password asks again");
    };
    assert!(wrong);
    assert!(matches!(
        open_with_password(name, bytes, "conspectus"),
        Outcome::Opened(_)
    ));
}

#[test]
fn damaged_and_unknown_files_say_why() {
    assert_eq!(
        failed(open_bytes(
            "x.pdf".into(),
            b"%PDF-1.4 but nothing else".to_vec(),
            &converter()
        )),
        ConspectusText::DamagedFile
    );
    assert_eq!(
        failed(open_bytes(
            "x.bin".into(),
            vec![0, 1, 2, 3, 4, 5],
            &converter()
        )),
        ConspectusText::UnsupportedFile
    );
}

#[test]
fn a_missing_or_empty_file_is_reported() {
    let dir = std::env::temp_dir().join(format!("conspectus-doc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let empty = dir.join("empty.pdf");
    std::fs::write(&empty, b"").unwrap();
    assert_eq!(
        failed(open(&empty, &converter())),
        ConspectusText::EmptyFile
    );
    assert_eq!(
        failed(open(&dir.join("absent.pdf"), &converter())),
        ConspectusText::DamagedFile
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

fn page_count(outcome: Outcome) -> usize {
    match outcome {
        Outcome::Opened(opened) => opened.source.page_count(),
        Outcome::Failed { text, .. } => panic!("did not open: {text:?}"),
        Outcome::NeedsPassword { .. } => panic!("asked for a password"),
    }
}

fn can_lay_out() -> bool {
    converter().can_lay_out()
}

/// A 2x1 24-bit BMP: one red pixel, one blue pixel.
fn tiny_bmp() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&(14u32 + 40 + 8).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&54u32.to_le_bytes());
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&2i32.to_le_bytes());
    bytes.extend_from_slice(&1i32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&24u16.to_le_bytes());
    bytes.extend_from_slice(&[0; 24]);
    bytes.extend_from_slice(&[0, 0, 255, 255, 0, 0, 0, 0]);
    bytes
}

#[test]
fn an_image_opens_as_one_page() {
    assert_eq!(
        page_count(open_bytes("p.bmp".into(), tiny_bmp(), &converter())),
        1
    );
}

#[test]
fn plain_text_is_laid_out_into_pages() {
    if !can_lay_out() {
        return;
    }
    let text = "una riga di prova\n".repeat(200).into_bytes();
    assert!(page_count(open_bytes("note.txt".into(), text, &converter())) >= 2);
}

#[test]
fn a_csv_file_becomes_a_table() {
    if !can_lay_out() {
        return;
    }
    let csv = b"nome,quantita\nmele,3\npere,5\n".to_vec();
    assert_eq!(
        page_count(open_bytes("conti.csv".into(), csv, &converter())),
        1
    );
}

#[test]
fn a_word_document_is_laid_out() {
    if !can_lay_out() {
        return;
    }
    let bytes = crate::office_support::docx("<w:p><w:r><w:t>Buongiorno</w:t></w:r></w:p>");
    assert_eq!(
        page_count(open_bytes("lettera.docx".into(), bytes, &converter())),
        1
    );
}

#[test]
fn without_fonts_text_says_it_is_not_shown_yet() {
    let none = aurea_conspectus_app::Converter::new(
        None,
        aurea_human_interfaces::localization::Locale::Italian,
    );
    assert_eq!(
        failed(open_bytes("a.txt".into(), b"ciao".to_vec(), &none)),
        ConspectusText::NotShownYet
    );
}

#[test]
fn a_damaged_word_file_is_reported_as_damaged() {
    if !can_lay_out() {
        return;
    }
    let bytes =
        crate::office_support::package(&[("word/document.xml", "<w:document><w:body><w:p")]);
    assert_eq!(
        failed(open_bytes("rotto.docx".into(), bytes, &converter())),
        ConspectusText::DamagedFile
    );
}
