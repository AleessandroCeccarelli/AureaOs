// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::BTreeMap;
use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

use crate::font::{FontSet, Slot};
use crate::{Layout, MAX_PAGES};

/// RGB colour, 0.0..=1.0.
pub(crate) type Rgb = (f32, f32, f32);
pub(crate) const BLACK: Rgb = (0.0, 0.0, 0.0);

struct Page {
    width: f32,
    height: f32,
    content: Content,
}

/// What was drawn with one face, needed to embed exactly that.
#[derive(Default)]
struct Used {
    glyphs: BTreeMap<u16, (char, f32)>,
}

/// Collects pages and writes them as a PDF.
///
/// Coordinates are in points with the origin at the **top left**, y growing
/// downwards, which is how layout thinks; they are flipped on output.
pub(crate) struct Canvas<'f> {
    fonts: &'f FontSet,
    pages: Vec<Page>,
    used: [Used; 5],
    truncated: bool,
    title: Option<String>,
}

impl<'f> Canvas<'f> {
    pub(crate) fn new(fonts: &'f FontSet) -> Self {
        Self {
            fonts,
            pages: Vec::new(),
            used: Default::default(),
            truncated: false,
            title: None,
        }
    }

    pub(crate) fn set_title(&mut self, title: &str) {
        self.title = Some(title.to_owned());
    }

    /// Starts a page; false when the page limit is reached (drawing then goes
    /// nowhere).
    pub(crate) fn new_page(&mut self, width: f32, height: f32) -> bool {
        if self.pages.len() >= MAX_PAGES {
            self.truncated = true;
            return false;
        }
        self.pages.push(Page {
            width,
            height,
            content: Content::new(),
        });
        true
    }

    pub(crate) fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub(crate) fn is_full(&self) -> bool {
        self.truncated
    }

    pub(crate) fn rect_stroke(&mut self, x: f32, y: f32, w: f32, h: f32, width: f32, color: Rgb) {
        let Some(page) = self.pages.last_mut() else {
            return;
        };
        let y = page.height - y - h;
        page.content
            .set_stroke_rgb(color.0, color.1, color.2)
            .set_line_width(width)
            .rect(x, y, w, h)
            .stroke();
    }

    pub(crate) fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Rgb) {
        let Some(page) = self.pages.last_mut() else {
            return;
        };
        let height = page.height;
        page.content
            .set_stroke_rgb(color.0, color.1, color.2)
            .set_line_width(width)
            .move_to(x1, height - y1)
            .line_to(x2, height - y2)
            .stroke();
    }

    /// Limits what follows to a rectangle until [`Canvas::restore`].
    pub(crate) fn clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let Some(page) = self.pages.last_mut() else {
            return;
        };
        let y = page.height - y - h;
        page.content
            .save_state()
            .rect(x, y, w, h)
            .clip_nonzero()
            .end_path();
    }

    pub(crate) fn restore(&mut self) {
        if let Some(page) = self.pages.last_mut() {
            page.content.restore_state();
        }
    }

    /// Draws `text` with its baseline at `baseline`. Characters the face
    /// lacks are drawn as its missing-glyph box.
    pub(crate) fn text(
        &mut self,
        slot: Slot,
        size: f32,
        x: f32,
        baseline: f32,
        text: &str,
        color: Rgb,
    ) {
        if text.is_empty() || self.pages.is_empty() {
            return;
        }
        let slot = self.fonts.resolve(slot);
        let measure = self.fonts.measure(slot);
        let mut bytes = Vec::with_capacity(text.len() * 2);
        for ch in text.chars() {
            let (gid, advance) = measure.glyph(ch).unwrap_or((0, measure.width(ch, 1000.0)));
            let per_mille = advance * 1000.0 / measure.units_per_em;
            self.used[slot.index()]
                .glyphs
                .entry(gid)
                .or_insert((ch, per_mille));
            bytes.extend_from_slice(&gid.to_be_bytes());
        }
        let page = self.pages.last_mut().expect("checked above");
        let name = font_name(slot);
        page.content
            .begin_text()
            .set_fill_rgb(color.0, color.1, color.2)
            .set_font(Name(name.as_bytes()), size)
            .next_line(x, page.height - baseline)
            .show(Str(&bytes))
            .end_text();
    }

    /// Width of `text` in the face used for `slot`.
    pub(crate) fn text_width(&self, slot: Slot, size: f32, text: &str) -> f32 {
        let measure = self.fonts.measure(self.fonts.resolve(slot));
        text.chars().map(|ch| measure.width(ch, size)).sum()
    }

    pub(crate) fn finish(mut self) -> Layout {
        let mut pdf = Pdf::new();
        let catalog = Ref::new(1);
        let page_tree = Ref::new(2);
        let mut next = 3;
        let mut alloc = || {
            let id = Ref::new(next);
            next += 1;
            id
        };

        // Fonts: only those that drew something.
        let mut resources: Vec<(Slot, Ref)> = Vec::new();
        for slot in Slot::ALL {
            if self.used[slot.index()].glyphs.is_empty() {
                continue;
            }
            let ids = FontIds {
                type0: alloc(),
                cid: alloc(),
                descriptor: alloc(),
                file: alloc(),
                to_unicode: alloc(),
            };
            write_font(&mut pdf, self.fonts, slot, &self.used[slot.index()], &ids);
            resources.push((slot, ids.type0));
        }

        let pages = std::mem::take(&mut self.pages);
        let mut page_ids = Vec::new();
        for page in pages {
            let page_id = alloc();
            let content_id = alloc();
            page_ids.push(page_id);
            let mut writer = pdf.page(page_id);
            writer
                .media_box(Rect::new(0.0, 0.0, page.width, page.height))
                .parent(page_tree)
                .contents(content_id);
            let mut page_resources = writer.resources();
            let mut fonts = page_resources.fonts();
            for (slot, id) in &resources {
                fonts.pair(Name(font_name(*slot).as_bytes()), *id);
            }
            fonts.finish();
            page_resources.finish();
            writer.finish();
            let data = compress(&page.content.finish());
            pdf.stream(content_id, &data).filter(Filter::FlateDecode);
        }
        pdf.catalog(catalog).pages(page_tree);
        pdf.pages(page_tree)
            .kids(page_ids.iter().copied())
            .count(page_ids.len() as i32);
        if let Some(title) = &self.title {
            let info = alloc();
            pdf.document_info(info).title(TextStr(title));
        }
        let page_count = page_ids.len();
        Layout {
            pdf: pdf.finish(),
            page_count,
            truncated: self.truncated,
        }
    }
}

struct FontIds {
    type0: Ref,
    cid: Ref,
    descriptor: Ref,
    file: Ref,
    to_unicode: Ref,
}

fn font_name(slot: Slot) -> String {
    format!("F{}", slot.index())
}

fn compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).expect("writing to memory");
    encoder.finish().expect("writing to memory")
}

/// Embeds the whole face (not a subset) and describes the glyphs that were
/// used, with their widths and the text they stand for so the PDF can be
/// searched and copied from.
fn write_font(pdf: &mut Pdf, fonts: &FontSet, slot: Slot, used: &Used, ids: &FontIds) {
    let measure = fonts.measure(slot);
    let base = format!("AureaConspectus{}", slot.index());
    let base_name = Name(base.as_bytes());
    let scale = 1000.0 / measure.units_per_em;

    pdf.type0_font(ids.type0)
        .base_font(base_name)
        .encoding_predefined(Name(b"Identity-H"))
        .descendant_font(ids.cid)
        .to_unicode(ids.to_unicode);

    let mut cid = pdf.cid_font(ids.cid);
    cid.subtype(CidFontType::Type2)
        .base_font(base_name)
        .system_info(SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"Identity"),
            supplement: 0,
        })
        .font_descriptor(ids.descriptor)
        .default_width(0.0)
        .cid_to_gid_map_predefined(Name(b"Identity"));
    let mut widths = cid.widths();
    for (gid, (_, width)) in &used.glyphs {
        widths.consecutive(*gid, [*width]);
    }
    widths.finish();
    cid.finish();

    let mut flags = FontFlags::NON_SYMBOLIC;
    if slot == Slot::Mono {
        flags |= FontFlags::FIXED_PITCH;
    }
    if matches!(slot, Slot::Italic | Slot::BoldItalic) {
        flags |= FontFlags::ITALIC;
    }
    pdf.font_descriptor(ids.descriptor)
        .name(base_name)
        .flags(flags)
        .bbox(Rect::new(
            -200.0,
            measure.descent * scale,
            1200.0,
            measure.ascent * scale,
        ))
        .italic_angle(0.0)
        .ascent(measure.ascent * scale)
        .descent(measure.descent * scale)
        .cap_height(measure.ascent * scale * 0.7)
        .stem_v(80.0)
        .font_file2(ids.file);

    let file = compress(fonts.data(slot));
    let mut stream = pdf.stream(ids.file, &file);
    stream.filter(Filter::FlateDecode);
    stream.pair(Name(b"Length1"), fonts.data(slot).len() as i32);
    stream.finish();

    let mut cmap = UnicodeCmap::new(
        Name(b"Adobe-Identity-UCS"),
        SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"UCS"),
            supplement: 0,
        },
    );
    for (gid, (ch, _)) in &used.glyphs {
        if *gid != 0 {
            cmap.pair(*gid, *ch);
        }
    }
    pdf.cmap(ids.to_unicode, &cmap.finish());
}
