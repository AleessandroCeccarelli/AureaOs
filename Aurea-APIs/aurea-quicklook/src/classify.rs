// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::detect_kind;
use aurea_conspectus_office::{OfficeKind, detect_office};

use crate::PreviewKind;

/// What the first bytes of a file say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Known(PreviewKind),
    /// A ZIP package: Word, Excel, PowerPoint or something else. Read the
    /// whole file and call [`classify_package`] to find out.
    Package,
    /// Not something Quick Look can present; it gets an information card.
    Unsupported,
}

/// Decides what a file is from its first bytes (512 are enough), never from
/// its name alone. The name only breaks ties the bytes cannot (an Ogg file
/// holds audio or video; `.mka` and `.wma` are audio in containers that
/// usually hold video).
pub fn classify(file_name: &str, head: &[u8]) -> Classification {
    if head.starts_with(b"PK\x03\x04") {
        return Classification::Package;
    }
    if let Some(media) = media_kind(&extension(file_name), head) {
        return Classification::Known(media);
    }
    match detect_kind(file_name, head) {
        Some(kind) => Classification::Known(kind.into()),
        None => Classification::Unsupported,
    }
}

/// Tells Word, Excel and PowerPoint packages apart by looking inside.
pub fn classify_package(bytes: &[u8]) -> Option<PreviewKind> {
    match detect_office(bytes) {
        Ok(Some(OfficeKind::Word)) => Some(PreviewKind::Word),
        Ok(Some(OfficeKind::Spreadsheet)) => Some(PreviewKind::Spreadsheet),
        Ok(Some(OfficeKind::Presentation)) => Some(PreviewKind::Presentation),
        _ => None,
    }
}

fn extension(file_name: &str) -> String {
    file_name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default()
}

fn media_kind(extension: &str, head: &[u8]) -> Option<PreviewKind> {
    use PreviewKind::{Audio, Video};
    // Audio with a clear signature.
    if head.starts_with(b"ID3") || head.starts_with(b"fLaC") {
        return Some(Audio);
    }
    // MPEG audio frame sync: 11 set bits.
    if head.len() >= 2 && head[0] == 0xFF && head[1] & 0xE0 == 0xE0 {
        return Some(Audio);
    }
    if head.len() >= 12 && &head[0..4] == b"RIFF" {
        return match &head[8..12] {
            b"WAVE" => Some(Audio),
            b"AVI " => Some(Video),
            _ => None,
        };
    }
    if head.len() >= 12 && &head[0..4] == b"FORM" && matches!(&head[8..12], b"AIFF" | b"AIFC") {
        return Some(Audio);
    }
    if head.starts_with(b"OggS") {
        return Some(if matches!(extension, "ogv" | "ogm") {
            Video
        } else {
            Audio
        });
    }
    // Matroska and WebM.
    if head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return Some(if extension == "mka" { Audio } else { Video });
    }
    // Windows Media (ASF).
    if head.starts_with(&[0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11]) {
        return Some(if extension == "wma" { Audio } else { Video });
    }
    // MPEG program stream.
    if head.starts_with(&[0x00, 0x00, 0x01, 0xBA]) {
        return Some(Video);
    }
    // ISO base media (MP4, M4A, MOV). Still images in the same family
    // (AVIF, HEIC) are not media.
    if head.len() >= 12 && &head[4..8] == b"ftyp" {
        let brand = &head[8..12];
        if matches!(
            brand,
            b"avif" | b"avis" | b"heic" | b"heix" | b"mif1" | b"msf1"
        ) {
            return None;
        }
        let audio_brand = matches!(brand, b"M4A " | b"M4B " | b"M4P ");
        return Some(if audio_brand || matches!(extension, "m4a" | "m4b") {
            Audio
        } else {
            Video
        });
    }
    None
}
