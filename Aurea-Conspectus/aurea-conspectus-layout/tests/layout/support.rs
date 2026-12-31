// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::path::Path;

use aurea_conspectus_core::{PageSource, RasterPage};
use aurea_conspectus_layout::{FontSet, Labels, Layout, Slot};
use aurea_conspectus_pdf::PdfDocument;

const FAMILIES: [[&str; 5]; 3] = [
    [
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Italic.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-BoldItalic.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
    ],
    [
        "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf",
        "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Bold.ttf",
        "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Italic.ttf",
        "/usr/share/fonts/liberation-sans-fonts/LiberationSans-BoldItalic.ttf",
        "/usr/share/fonts/liberation-mono-fonts/LiberationMono-Regular.ttf",
    ],
    [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-BoldOblique.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ],
];

/// A font set from the system, or `None` (the test is then skipped).
pub fn fonts() -> Option<FontSet> {
    for family in FAMILIES {
        if !Path::new(family[0]).exists() {
            continue;
        }
        let mut set = FontSet::new(std::fs::read(family[0]).ok()?)?;
        let slots = [Slot::Bold, Slot::Italic, Slot::BoldItalic, Slot::Mono];
        for (slot, path) in slots.into_iter().zip(&family[1..]) {
            if let Ok(data) = std::fs::read(path) {
                set.set(slot, data);
            }
        }
        return Some(set);
    }
    eprintln!("SKIPPED: no TrueType font found (install Liberation or DejaVu fonts)");
    None
}

/// Binds `fonts` or skips the test.
macro_rules! need_fonts {
    () => {
        match $crate::support::fonts() {
            Some(fonts) => fonts,
            None => return,
        }
    };
}
pub(crate) use need_fonts;

pub fn labels() -> Labels {
    Labels {
        image: "image".into(),
        chart: "chart".into(),
        drawing: "drawing".into(),
    }
}

pub fn open(layout: &Layout) -> PdfDocument {
    assert!(layout.pdf.starts_with(b"%PDF-"));
    let document = PdfDocument::open(layout.pdf.clone()).expect("the layout is a valid PDF");
    assert_eq!(document.page_count(), layout.page_count);
    document
}

/// Page `index` drawn at 96 dpi.
pub fn page(document: &PdfDocument, index: usize) -> RasterPage {
    document.render(index, 1.0).expect("page renders")
}

/// How many pixels in the rectangle are not white.
pub fn ink(page: &RasterPage, x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
    let mut count = 0;
    for y in y0..y1.min(page.height()) {
        for x in x0..x1.min(page.width()) {
            let at = ((y * page.width() + x) * 4) as usize;
            if page.rgba()[at..at + 3] != [255, 255, 255] {
                count += 1;
            }
        }
    }
    count
}

pub fn all_ink(page: &RasterPage) -> usize {
    ink(page, 0, 0, page.width(), page.height())
}
