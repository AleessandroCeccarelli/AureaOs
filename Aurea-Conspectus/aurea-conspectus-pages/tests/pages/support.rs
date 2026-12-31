// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::PageSource;
use aurea_conspectus_pdf::PdfDocument;

/// Builds a PDF with one page per width in `widths` (points); a page is
/// told apart from the others by its width.
pub fn pdf_with_widths(widths: &[u32]) -> Vec<u8> {
    build(widths, false)
}

/// Same, but the page size and rotation are inherited from a nested page
/// tree node instead of being written on each page.
pub fn pdf_with_inherited_attributes(width: u32, pages: usize) -> Vec<u8> {
    build(&vec![width; pages], true)
}

fn build(widths: &[u32], inherited: bool) -> Vec<u8> {
    // 1 catalog, 2 root pages, 3 inner pages node (inherited only), then pages.
    let first_page = 4;
    let kids: Vec<String> = (0..widths.len())
        .map(|i| format!("{} 0 R", first_page + i))
        .collect();
    let mut objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        if inherited {
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into()
        } else {
            format!(
                "<< /Type /Pages /Kids [{}] /Count {} >>",
                kids.join(" "),
                widths.len()
            )
        },
        if inherited {
            format!(
                "<< /Type /Pages /Parent 2 0 R /Kids [{}] /Count {} /MediaBox [0 0 {} 200] /Rotate 90 >>",
                kids.join(" "),
                widths.len(),
                widths[0]
            )
        } else {
            "<< /Type /Pages /Kids [] /Count 0 >>".into()
        },
    ];
    for (i, width) in widths.iter().enumerate() {
        let parent = if inherited { 3 } else { 2 };
        let content = first_page + widths.len() + i;
        let media = if inherited {
            String::new()
        } else {
            format!("/MediaBox [0 0 {width} 200] ")
        };
        objects.push(format!(
            "<< /Type /Page /Parent {parent} 0 R {media}/Contents {content} 0 R >>"
        ));
    }
    for _ in widths {
        let stream = "1 0 0 rg 0 0 50 200 re f";
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}\nendstream",
            stream.len()
        ));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", index + 1));
    }
    let xref = out.len();
    out.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for offset in offsets {
        out.push_str(&format!("{offset:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    ));
    out.into_bytes()
}

/// The widths (points, rounded) of the pages of a PDF, as the renderer
/// sees them, before rotation. Pages with a quarter-turn report their
/// unrotated width here, so use [`shown_sizes`] to see the rotation.
pub fn widths(bytes: &[u8]) -> Vec<u32> {
    let document = PdfDocument::open(bytes.to_vec()).unwrap();
    (0..document.page_count())
        .map(|page| (document.page_size(page).unwrap().width * 0.75).round() as u32)
        .collect()
}

/// Width and height of each page as shown, in points.
pub fn shown_sizes(bytes: &[u8]) -> Vec<(u32, u32)> {
    let document = PdfDocument::open(bytes.to_vec()).unwrap();
    (0..document.page_count())
        .map(|page| {
            let size = document.page_size(page).unwrap();
            (
                (size.width * 0.75).round() as u32,
                (size.height * 0.75).round() as u32,
            )
        })
        .collect()
}
