// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

/// Builds a valid PDF whose pages are all `width` x `height` points and
/// whose every page paints one red rectangle covering the left half.
pub fn red_left_half(pages: usize, width: u32, height: u32) -> Vec<u8> {
    let mut objects: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into()];
    let kids: Vec<String> = (0..pages).map(|i| format!("{} 0 R", 3 + i * 2)).collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {pages} >>",
        kids.join(" ")
    ));
    for i in 0..pages {
        let content = 4 + i * 2;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Contents {content} 0 R >>"
        ));
        let stream = format!("1 0 0 rg 0 0 {} {height} re f", width / 2);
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

/// A typography over a one-face catalog built from a font file every Linux
/// test machine has, or `None` (the test skips). Tests build the catalog
/// themselves; the application only ever receives one from the font service.
pub fn typography() -> Option<aurea_conspectus_app::Typography> {
    let manager = aurea_ui_paint::TextRunManager::new(test_catalog()?, 14.0).ok()?;
    aurea_conspectus_app::Typography::new(manager).ok()
}

/// A converter that lays out with the same one-face test catalog.
pub fn converter() -> aurea_conspectus_app::Converter {
    use aurea_human_interfaces::localization::Locale;

    match test_catalog() {
        Some(catalog) => aurea_conspectus_app::Converter::from_catalog(&catalog, Locale::Italian),
        None => aurea_conspectus_app::Converter::new(None, Locale::Italian),
    }
}

fn test_catalog() -> Option<std::sync::Arc<aurea_font_services::FontCatalog>> {
    use std::sync::Arc;

    use aurea_font_services::{
        CatalogGeneration, FontCatalogBuilder, FontEmojiSupport, FontFaceId, FontFaceInfo,
        FontFaceStyle, FontWeight,
    };

    let bytes = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ]
    .iter()
    .find_map(|path| std::fs::read(path).ok())?;
    let info = FontFaceInfo {
        id: FontFaceId(1),
        family: "Aurea Test Sans".to_owned(),
        style_name: "Regular".to_owned(),
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        emoji_support: FontEmojiSupport::Unspecified,
        source_id: "test/aurea-test-sans.ttf".to_owned(),
        upstream_url: None,
        license_id: None,
        license_path: None,
        variation_axes: Vec::new(),
        face_index: 0,
    };
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(1));
    builder
        .add_face(info, Arc::<[u8]>::from(bytes), true)
        .ok()?;
    Some(Arc::new(builder.build().ok()?))
}
