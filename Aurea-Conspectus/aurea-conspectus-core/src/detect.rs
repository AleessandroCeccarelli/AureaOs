// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_media::ImageFormat;

use crate::DocumentKind;

/// Decides what a file is from its first bytes, using the name only as a
/// hint for plain text (text has no signature).
///
/// `head` should hold at least the first 512 bytes of the file (less is fine
/// for small files). A wrong extension never fools the detection: a PNG named
/// `.txt` is still an image.
pub fn detect_kind(file_name: &str, head: &[u8]) -> Option<DocumentKind> {
    if head.is_empty() {
        return None;
    }
    if head.starts_with(b"%PDF-") {
        return Some(DocumentKind::Pdf);
    }
    if let Some(format) = image_format(head) {
        return Some(DocumentKind::Image(format));
    }
    if looks_like_text(head) && !is_known_binary_name(file_name) {
        return Some(DocumentKind::Text);
    }
    None
}

fn image_format(head: &[u8]) -> Option<ImageFormat> {
    if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(ImageFormat::Png)
    } else if head.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else if head.starts_with(&[b'I', b'I', 42, 0]) || head.starts_with(&[b'M', b'M', 0, 42]) {
        Some(ImageFormat::Tiff)
    } else if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some(ImageFormat::WebP)
    } else if head.len() >= 12 && &head[4..8] == b"ftyp" && &head[8..12] == b"avif" {
        Some(ImageFormat::Avif)
    } else {
        None
    }
}

/// Text has no NUL bytes and is valid UTF-8 (a truncated final character in
/// the sample is tolerated) or, failing that, mostly printable Latin-1.
fn looks_like_text(head: &[u8]) -> bool {
    if head.contains(&0) {
        return false;
    }
    match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(error) if error.error_len().is_none() => true,
        Err(_) => {
            let printable = head
                .iter()
                .filter(|byte| matches!(**byte, b'\n' | b'\r' | b'\t' | 0x20..=0x7E | 0xA0..=0xFF))
                .count();
            printable * 100 >= head.len() * 95
        }
    }
}

/// Extensions that are never plain text even if the sampled bytes happen to
/// look printable (an empty or tiny archive, for example).
fn is_known_binary_name(file_name: &str) -> bool {
    let Some((_, extension)) = file_name.rsplit_once('.') else {
        return false;
    };
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "zip" | "gz" | "xz" | "bz2" | "7z" | "rar" | "exe" | "so" | "o" | "bin" | "iso"
    )
}
