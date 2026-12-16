use std::path::PathBuf;

use super::backend::{FontBackend, FontBackendConfig};
use super::cache::{GlyphCache, GlyphKey, MAX_CACHE_ENTRIES};
use super::discovery::FontCandidate;
use super::error::FontBackendError;
use super::family::{MAX_FALLBACK_FACES, select};
use crate::{
    Color, GlyphBitmap, GlyphPixelFormat, TextDirection, TextRun, TextRunCell, TextRunStyle,
    TextShaper,
};

fn candidate(family: &str, bold: bool, italic: bool, monospace: bool) -> FontCandidate {
    FontCandidate {
        path: PathBuf::from(format!("/fonts/{family}-{bold}-{italic}.ttf")),
        index: 0,
        family: family.to_owned(),
        bold,
        italic,
        monospace,
    }
}

fn bitmap(bytes: usize) -> GlyphBitmap {
    GlyphBitmap {
        width: bytes as u16,
        height: 1,
        bearing_x: 0,
        bearing_y: 1,
        format: GlyphPixelFormat::Alpha8,
        pixels: vec![255; bytes],
    }
}

fn key(glyph_id: u32) -> GlyphKey {
    GlyphKey {
        face: 0,
        glyph_id,
        synthetic_bold: false,
        synthetic_italic: false,
    }
}

fn style(bold: bool, italic: bool) -> TextRunStyle {
    TextRunStyle {
        foreground: Color::rgba(255, 255, 255, 255),
        bold,
        italic,
        faint: false,
    }
}

fn run<'a>(texts: &[&'a str], style: TextRunStyle) -> TextRun<'a> {
    TextRun {
        row: 0,
        start_column: 2,
        direction: TextDirection::LeftToRight,
        style,
        cells: texts
            .iter()
            .enumerate()
            .map(|(index, text)| TextRunCell {
                column: 2 + index,
                column_span: 1,
                text,
            })
            .collect(),
    }
}

/// A backend over real system fonts, or `None` on machines without any.
fn system_backend() -> Option<FontBackend> {
    FontBackend::new(&FontBackendConfig::default()).ok()
}

#[test]
fn selection_honours_the_requested_family_and_styles() {
    let installed = [
        candidate("DejaVu Sans Mono", false, false, true),
        candidate("DejaVu Sans Mono", true, false, true),
        candidate("Fira Code", false, false, true),
        candidate("Fira Code", false, true, true),
    ];
    let chosen = select(&installed, Some("fira code")).unwrap();
    assert_eq!(chosen.regular.family, "Fira Code");
    assert!(chosen.italic.is_some());
    assert!(chosen.bold.is_none());
    assert!(
        chosen
            .fallbacks
            .iter()
            .all(|face| face.family != "Fira Code")
    );
}

#[test]
fn selection_uses_the_preference_order_without_a_request() {
    let installed = [
        candidate("Zzz Mono", false, false, true),
        candidate("DejaVu Sans Mono", false, false, true),
    ];
    assert_eq!(
        select(&installed, None).unwrap().regular.family,
        "DejaVu Sans Mono"
    );
    assert_eq!(
        select(&installed, Some("Missing")).unwrap().regular.family,
        "DejaVu Sans Mono"
    );
}

#[test]
fn selection_refuses_proportional_only_systems() {
    let installed = [candidate("Inter", false, false, false)];
    assert_eq!(
        select(&installed, None).unwrap_err(),
        FontBackendError::NoMonospaceFont
    );
}

#[test]
fn fallbacks_are_bounded_unique_and_exclude_the_primary() {
    let mut installed = vec![candidate("Primary Mono", false, false, true)];
    for number in 0..20 {
        installed.push(candidate(
            &format!("Noto Sans Symbols {number}"),
            false,
            false,
            false,
        ));
    }
    let chosen = select(&installed, None).unwrap();
    assert_eq!(chosen.fallbacks.len(), MAX_FALLBACK_FACES);
    assert!(
        chosen
            .fallbacks
            .iter()
            .all(|face| face.family != "Primary Mono")
    );
}

#[test]
fn glyph_cache_stays_within_entry_and_byte_bounds() {
    let mut cache = GlyphCache::default();
    for id in 0..(MAX_CACHE_ENTRIES as u32 + 100) {
        cache.insert(key(id), Some(bitmap(8)));
    }
    assert_eq!(cache.len(), MAX_CACHE_ENTRIES);
    assert!(cache.get(&key(0)).is_none());
    assert!(cache.get(&key(MAX_CACHE_ENTRIES as u32 + 99)).is_some());

    cache.clear();
    assert_eq!((cache.len(), cache.bytes()), (0, 0));
    cache.insert(key(1), None);
    assert!(matches!(cache.get(&key(1)), Some(None)));
}

#[test]
fn invalid_sizes_are_rejected() {
    for size in [0.0, 5.9, 96.1, f32::NAN, f32::INFINITY] {
        let config = FontBackendConfig {
            size_px: size,
            ..FontBackendConfig::default()
        };
        assert_eq!(
            FontBackend::new(&config).err(),
            Some(FontBackendError::InvalidSize)
        );
    }
}

#[test]
fn cell_metrics_are_positive_and_grow_with_the_size() {
    let Some(mut backend) = system_backend() else {
        return;
    };
    let small = backend.metrics();
    assert!(small.cell_width > 0 && small.cell_height > 0);
    assert!(small.baseline > 0 && small.baseline <= small.cell_height);
    let large = backend
        .set_size_px(small_size_times(&backend, 2.0))
        .unwrap();
    assert!(large.cell_width > small.cell_width);
    assert!(large.cell_height > small.cell_height);
    assert!(backend.set_size_px(1.0).is_err());
}

fn small_size_times(backend: &FontBackend, factor: f32) -> f32 {
    backend.size_px() * factor
}

#[test]
fn a_shaped_run_validates_and_stays_on_the_cell_grid() {
    let Some(mut backend) = system_backend() else {
        return;
    };
    let metrics = backend.metrics();
    let input = run(&["H", "i", " ", "!"], style(false, false));
    let shaped = backend
        .shape(&input, metrics.cell_width, metrics.cell_height)
        .unwrap();
    shaped.validate(&input).unwrap();
    assert_eq!(
        shaped.advance_x_26_6,
        4 * i32::from(metrics.cell_width) * 64
    );
    // The space has no image; the three visible cells each produce one.
    assert_eq!(shaped.glyphs.len(), 3);
    let origin_h = shaped.glyphs[0].origin_x_26_6;
    let origin_i = shaped.glyphs[1].origin_x_26_6;
    assert_eq!(origin_i - origin_h, i32::from(metrics.cell_width) * 64);
}

#[test]
fn repeated_runs_reuse_the_glyph_cache() {
    let Some(mut backend) = system_backend() else {
        return;
    };
    let metrics = backend.metrics();
    let input = run(&["a", "b", "a", "b"], style(false, false));
    backend
        .shape(&input, metrics.cell_width, metrics.cell_height)
        .unwrap();
    let after_first = backend.cached_glyph_count();
    backend
        .shape(&input, metrics.cell_width, metrics.cell_height)
        .unwrap();
    assert_eq!(backend.cached_glyph_count(), after_first);
    assert_eq!(after_first, 2);
    assert!(backend.cached_glyph_bytes() > 0);
}

#[test]
fn bold_and_italic_runs_shape_without_error() {
    let Some(mut backend) = system_backend() else {
        return;
    };
    let metrics = backend.metrics();
    for (bold, italic) in [(true, false), (false, true), (true, true)] {
        let input = run(&["A", "g"], style(bold, italic));
        let shaped = backend
            .shape(&input, metrics.cell_width, metrics.cell_height)
            .unwrap();
        shaped.validate(&input).unwrap();
        assert_eq!(shaped.glyphs.len(), 2);
    }
}

#[test]
fn combining_marks_stay_in_their_cell() {
    let Some(mut backend) = system_backend() else {
        return;
    };
    let metrics = backend.metrics();
    let input = run(&["e\u{301}", "x"], style(false, false));
    let shaped = backend
        .shape(&input, metrics.cell_width, metrics.cell_height)
        .unwrap();
    shaped.validate(&input).unwrap();
    let first_cell_end = "e\u{301}".len();
    for glyph in shaped
        .glyphs
        .iter()
        .filter(|glyph| glyph.cluster_start == 0)
    {
        assert_eq!(glyph.cluster_end, first_cell_end);
        assert!(glyph.origin_x_26_6 < i32::from(metrics.cell_width) * 64);
    }
}

#[test]
fn invalid_runs_are_rejected_before_shaping() {
    let Some(mut backend) = system_backend() else {
        return;
    };
    let mut input = run(&["a"], style(false, false));
    input.cells[0].text = "";
    assert!(backend.shape(&input, 8, 16).is_err());
    let valid = run(&["a"], style(false, false));
    assert!(backend.shape(&valid, 0, 16).is_err());
}
