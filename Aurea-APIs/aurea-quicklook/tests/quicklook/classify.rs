// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_quicklook::{Classification, PreviewKind, classify, classify_package};

fn kind(name: &str, head: &[u8]) -> Classification {
    classify(name, head)
}

#[test]
fn documents_and_images_are_found_by_their_bytes_not_their_name() {
    assert_eq!(
        kind("holiday.txt", b"%PDF-1.7 ..."),
        Classification::Known(PreviewKind::Pdf)
    );
    assert_eq!(
        kind("note", "ciao\n".as_bytes()),
        Classification::Known(PreviewKind::Text)
    );
    assert_eq!(
        kind(
            "x.dat",
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0]
        ),
        Classification::Known(PreviewKind::Image)
    );
}

#[test]
fn audio_is_recognised() {
    let cases: [(&str, &[u8]); 6] = [
        ("a.mp3", b"ID3\x04\0\0\0\0"),
        ("a.mp3", &[0xFF, 0xFB, 0x90, 0x00]),
        (
            "a.flac",
            b"fLaC\0\0\0\"
",
        ),
        ("a.wav", b"RIFF\x24\0\0\0WAVEfmt "),
        ("a.aiff", b"FORM\0\0\0\0AIFFCOMM"),
        ("a.ogg", b"OggS\0\x02\0\0"),
    ];
    for (name, head) in cases {
        assert_eq!(
            kind(name, head),
            Classification::Known(PreviewKind::Audio),
            "{name}"
        );
    }
}

#[test]
fn video_is_recognised() {
    let cases: [(&str, &[u8]); 5] = [
        ("v.mp4", b"\0\0\0\x18ftypmp42\0\0\0\0"),
        ("v.mov", b"\0\0\0\x14ftypqt  \0\0\0\0"),
        ("v.avi", b"RIFF\x24\0\0\0AVI LIST"),
        ("v.mkv", &[0x1A, 0x45, 0xDF, 0xA3, 0x01]),
        ("v.mpg", &[0x00, 0x00, 0x01, 0xBA, 0x44]),
    ];
    for (name, head) in cases {
        assert_eq!(
            kind(name, head),
            Classification::Known(PreviewKind::Video),
            "{name}"
        );
    }
}

#[test]
fn the_name_only_breaks_ties_the_bytes_leave_open() {
    let ogg = b"OggS\0\x02\0\0";
    assert_eq!(
        kind("clip.ogv", ogg),
        Classification::Known(PreviewKind::Video)
    );
    assert_eq!(
        kind("song.ogg", ogg),
        Classification::Known(PreviewKind::Audio)
    );
    let mkv = [0x1A, 0x45, 0xDF, 0xA3, 0x01];
    assert_eq!(
        kind("song.mka", &mkv),
        Classification::Known(PreviewKind::Audio)
    );
    let m4a = b"\0\0\0\x18ftypM4A \0\0\0\0";
    assert_eq!(
        kind("song.m4a", m4a),
        Classification::Known(PreviewKind::Audio)
    );
    let isom = b"\0\0\0\x18ftypisom\0\0\0\0";
    assert_eq!(
        kind("song.m4a", isom),
        Classification::Known(PreviewKind::Audio)
    );
    assert_eq!(
        kind("clip.mp4", isom),
        Classification::Known(PreviewKind::Video)
    );
}

#[test]
fn a_still_image_in_the_mp4_family_is_not_video() {
    let avif = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1";
    assert_eq!(
        kind("a.avif", avif),
        Classification::Known(PreviewKind::Image)
    );
    let heic = b"\0\0\0\x18ftypheic\0\0\0\0";
    assert_eq!(kind("a.heic", heic), Classification::Unsupported);
}

#[test]
fn binary_data_is_unsupported_and_zip_needs_a_look_inside() {
    assert_eq!(
        kind("x.bin", &[0, 1, 2, 3, 0, 0]),
        Classification::Unsupported
    );
    assert_eq!(kind("x.docx", b"PK\x03\x04rest"), Classification::Package);
    assert_eq!(kind("empty", b""), Classification::Unsupported);
}

#[test]
fn a_package_is_told_apart_by_its_parts() {
    // A tiny stored ZIP with a single entry named after the OOXML main part.
    fn zip(name: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let body = b"<x/>";
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend_from_slice(&0u32.to_le_bytes()); // crc (not checked unless read)
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(body);
        let central = out.len() as u32;
        out.extend_from_slice(b"PK\x01\x02");
        out.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0; 12]);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        let central_size = out.len() as u32 - central;
        out.extend_from_slice(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
        out.extend_from_slice(&central_size.to_le_bytes());
        out.extend_from_slice(&central.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
    assert_eq!(
        classify_package(&zip("word/document.xml")),
        Some(PreviewKind::Word)
    );
    assert_eq!(
        classify_package(&zip("xl/workbook.xml")),
        Some(PreviewKind::Spreadsheet)
    );
    assert_eq!(
        classify_package(&zip("ppt/presentation.xml")),
        Some(PreviewKind::Presentation)
    );
    assert_eq!(classify_package(&zip("readme.txt")), None);
    assert_eq!(classify_package(b"not a zip"), None);
}
