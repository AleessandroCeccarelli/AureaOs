use super::paint_overlay;
use crate::TerminalPalette;
use crate::chrome::IconCache;
use crate::font_backend::UiFont;
use crate::overlay::{FindState, Overlay, PaletteState};

fn frame(width: u32, height: u32) -> Vec<u8> {
    vec![255u8; (width * height * 4) as usize]
}

#[test]
fn palette_changes_pixels_and_none_changes_nothing() {
    let Ok(mut font) = UiFont::new(15.0) else {
        return;
    };
    let (width, height) = (800u32, 500u32);
    let palette = TerminalPalette::light();
    let mut untouched = frame(width, height);
    let original = untouched.clone();
    paint_overlay(
        &mut untouched,
        (width, height),
        1,
        palette,
        &Overlay::None,
        &mut font,
        &mut IconCache::default(),
    );
    assert_eq!(untouched, original);

    let mut painted = frame(width, height);
    let overlay = Overlay::Palette(PaletteState::default());
    paint_overlay(
        &mut painted,
        (width, height),
        1,
        palette,
        &overlay,
        &mut font,
        &mut IconCache::default(),
    );
    assert_ne!(painted, original);
}

#[test]
fn find_bar_draws_in_narrow_windows_without_panicking() {
    let Ok(mut font) = UiFont::new(15.0) else {
        return;
    };
    let (width, height) = (200u32, 200u32);
    let mut bytes = frame(width, height);
    let mut state = FindState::default();
    state.push_text("error");
    paint_overlay(
        &mut bytes,
        (width, height),
        1,
        TerminalPalette::dark(),
        &Overlay::Find(state),
        &mut font,
        &mut IconCache::default(),
    );
}

#[test]
fn overlay_scales_to_device_pixels() {
    let Ok(mut font) = UiFont::with_scale(15.0, 2) else {
        return;
    };
    let (width, height) = (1200u32, 800u32);
    let original = frame(width, height);
    let mut painted = original.clone();
    paint_overlay(
        &mut painted,
        (width, height),
        2,
        TerminalPalette::light(),
        &Overlay::Palette(PaletteState::default()),
        &mut font,
        &mut IconCache::default(),
    );
    assert_ne!(painted, original);
}

#[test]
fn preferences_card_draws() {
    let Ok(mut font) = UiFont::new(15.0) else {
        return;
    };
    let (width, height) = (800u32, 500u32);
    let original = frame(width, height);
    let mut painted = original.clone();
    let state = crate::overlay::PreferencesState::new(
        &aurea_terminal_runtime::TerminalPreferences::default(),
    );
    paint_overlay(
        &mut painted,
        (width, height),
        1,
        TerminalPalette::light(),
        &Overlay::Preferences(state),
        &mut font,
        &mut IconCache::default(),
    );
    assert_ne!(painted, original);
}
