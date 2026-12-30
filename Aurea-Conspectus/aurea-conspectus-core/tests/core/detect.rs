// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{DocumentKind, detect_kind};
use aurea_media::ImageFormat;

#[test]
fn a_pdf_is_recognised_by_its_signature_not_its_name() {
    assert_eq!(
        detect_kind("report.txt", b"%PDF-1.7\n..."),
        Some(DocumentKind::Pdf)
    );
}

#[test]
fn images_are_recognised_by_signature() {
    let cases: [(&[u8], ImageFormat); 5] = [
        (&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0], ImageFormat::Jpeg),
        (
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0],
            ImageFormat::Png,
        ),
        (b"BM\x00\x00\x00\x00", ImageFormat::Bmp),
        (b"II*\0\x08\0\0\0", ImageFormat::Tiff),
        (b"RIFF\x10\0\0\0WEBPVP8 ", ImageFormat::WebP),
    ];
    for (head, format) in cases {
        assert_eq!(
            detect_kind("file.bin", head),
            Some(DocumentKind::Image(format))
        );
    }
}

#[test]
fn avif_is_recognised_by_its_brand() {
    let head = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1";
    assert_eq!(
        detect_kind("a.avif", head),
        Some(DocumentKind::Image(ImageFormat::Avif))
    );
}

#[test]
fn utf8_and_latin1_text_are_text() {
    assert_eq!(
        detect_kind("note", "ciao, è tutto\n".as_bytes()),
        Some(DocumentKind::Text)
    );
    assert_eq!(
        detect_kind("old", b"caff\xE8 e t\xE9\n"),
        Some(DocumentKind::Text)
    );
}

#[test]
fn a_sample_that_cuts_a_utf8_character_is_still_text() {
    let bytes = "perché".as_bytes();
    assert_eq!(
        detect_kind("n", &bytes[..bytes.len() - 1]),
        Some(DocumentKind::Text)
    );
}

#[test]
fn binary_data_empty_input_and_archives_are_not_documents() {
    assert_eq!(detect_kind("x", b"ab\0cd"), None);
    assert_eq!(detect_kind("x", b""), None);
    assert_eq!(detect_kind("backup.zip", b"plain looking"), None);
}
