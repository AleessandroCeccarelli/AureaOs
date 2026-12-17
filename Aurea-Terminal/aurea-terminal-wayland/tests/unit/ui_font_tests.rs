use std::path::PathBuf;

use super::{UiFont, choose_ui_candidate};
use crate::font_backend::discovery::FontCandidate;

fn candidate(family: &str, monospace: bool, bold: bool) -> FontCandidate {
    FontCandidate {
        path: PathBuf::from(family),
        index: 0,
        family: family.into(),
        bold,
        italic: false,
        monospace,
    }
}

#[test]
fn preferred_proportional_regular_face_wins() {
    let list = [
        candidate("DejaVu Sans", false, false),
        candidate("Noto Sans", false, true),
        candidate("Noto Sans", false, false),
        candidate("Source Code Pro", true, false),
    ];
    assert_eq!(choose_ui_candidate(&list).unwrap().family, "Noto Sans");
    assert!(!choose_ui_candidate(&list).unwrap().bold);
}

#[test]
fn monospace_fonts_are_never_ui_fonts() {
    let list = [candidate("Source Code Pro", true, false)];
    assert!(choose_ui_candidate(&list).is_none());
}

#[test]
fn text_is_measured_and_drawn_proportionally() {
    let Ok(mut font) = UiFont::new(15.0) else {
        return; // no proportional font on this machine
    };
    assert!(font.measure("iiii") < font.measure("MMMM"));
    let fitted = font.fit("a very long tab title indeed", 60.0);
    assert!(fitted.ends_with('…') && font.measure(&fitted) <= 60.0);
    let (width, height) = (80u32, 30u32);
    let mut bytes = vec![255u8; (width * height * 4) as usize];
    font.draw(&mut bytes, width, (2.0, 20), "File", (0, 0, 0));
    assert!(bytes.chunks(4).any(|pixel| pixel[0] < 128));
}
