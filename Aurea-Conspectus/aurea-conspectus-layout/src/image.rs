// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::io::Write;

use aurea_conspectus_core::ImageDocument;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, TextStr};

use crate::Layout;

/// A4 in points.
const A4: (f32, f32) = (595.276, 841.89);
/// Blank border kept around the picture, in points (about 12.7 mm).
const MARGIN: f32 = 36.0;

/// Turns an image into a one-page PDF for printing and "Save as PDF".
///
/// The page is A4, portrait or landscape to suit the picture. The picture is
/// fitted inside the margins, keeps its proportions, is centred, and
/// transparent parts are composited over white paper. Pixels are stored
/// losslessly (Flate), so the print is as sharp as the source.
pub fn layout_image(image: &ImageDocument, title: Option<&str>) -> Layout {
    let source = image.image();
    let (width, height) = (source.width() as usize, source.height() as usize);

    let mut rgb = Vec::with_capacity(width * height * 3);
    for pixel in source.pixels().chunks_exact(4) {
        let alpha = u16::from(pixel[3]);
        for &channel in &pixel[..3] {
            let mixed = (u16::from(channel) * alpha + 255 * (255 - alpha) + 127) / 255;
            rgb.push(mixed as u8);
        }
    }

    let landscape = width > height;
    let (page_w, page_h) = if landscape { (A4.1, A4.0) } else { A4 };
    let (room_w, room_h) = (page_w - 2.0 * MARGIN, page_h - 2.0 * MARGIN);
    let scale = (room_w / width as f32).min(room_h / height as f32);
    let (draw_w, draw_h) = (width as f32 * scale, height as f32 * scale);
    let (x, y) = ((page_w - draw_w) / 2.0, (page_h - draw_h) / 2.0);

    let mut pdf = Pdf::new();
    let (catalog, tree, page, content, picture) = (
        Ref::new(1),
        Ref::new(2),
        Ref::new(3),
        Ref::new(4),
        Ref::new(5),
    );
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree).kids([page]).count(1);

    let mut writer = pdf.page(page);
    writer
        .media_box(Rect::new(0.0, 0.0, page_w, page_h))
        .parent(tree)
        .contents(content);
    writer.resources().x_objects().pair(Name(b"Im0"), picture);
    writer.finish();

    let mut draw = Content::new();
    draw.save_state();
    draw.transform([draw_w, 0.0, 0.0, draw_h, x, y]);
    draw.x_object(Name(b"Im0"));
    draw.restore_state();
    pdf.stream(content, &compress(&draw.finish()))
        .filter(Filter::FlateDecode);

    let pixels = compress(&rgb);
    let mut xobject = pdf.image_xobject(picture, &pixels);
    xobject.filter(Filter::FlateDecode);
    xobject.width(width as i32);
    xobject.height(height as i32);
    xobject.color_space().device_rgb();
    xobject.bits_per_component(8);
    xobject.finish();

    if let Some(title) = title {
        pdf.document_info(Ref::new(6)).title(TextStr(title));
    }
    Layout {
        pdf: pdf.finish(),
        page_count: 1,
        truncated: false,
    }
}

fn compress(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    let _ = encoder.write_all(bytes);
    encoder.finish().unwrap_or_default()
}
