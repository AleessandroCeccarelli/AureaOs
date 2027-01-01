// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_app::{Outcome, open, open_bytes, open_with_password};
use aurea_human_interfaces::localization::ConspectusText;

use crate::pdf_support::red_left_half;

const LOCKED: &[u8] = include_bytes!("fixtures/locked-aes256.pdf");

fn failed(outcome: Outcome) -> ConspectusText {
    match outcome {
        Outcome::Failed { text, .. } => text,
        _ => panic!("expected a failure"),
    }
}

#[test]
fn a_pdf_opens_with_the_size_of_every_page() {
    let Outcome::Opened(opened) = open_bytes("a.pdf".into(), red_left_half(3, 600, 800)) else {
        panic!("should open");
    };
    assert_eq!(opened.name, "a.pdf");
    assert_eq!(opened.sizes.len(), 3);
    assert_eq!(opened.source.page_count(), 3);
}

#[test]
fn a_protected_pdf_asks_for_the_password_then_opens() {
    let Outcome::NeedsPassword { name, bytes, wrong } = open_bytes("l.pdf".into(), LOCKED.to_vec())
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
            b"%PDF-1.4 but nothing else".to_vec()
        )),
        ConspectusText::DamagedFile
    );
    assert_eq!(
        failed(open_bytes("x.bin".into(), vec![0, 1, 2, 3, 4, 5])),
        ConspectusText::UnsupportedFile
    );
}

#[test]
fn a_missing_or_empty_file_is_reported() {
    let dir = std::env::temp_dir().join(format!("conspectus-doc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let empty = dir.join("empty.pdf");
    std::fs::write(&empty, b"").unwrap();
    assert_eq!(failed(open(&empty)), ConspectusText::EmptyFile);
    assert_eq!(
        failed(open(&dir.join("absent.pdf"))),
        ConspectusText::DamagedFile
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
