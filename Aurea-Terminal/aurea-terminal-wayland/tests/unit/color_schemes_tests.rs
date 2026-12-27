use super::scheme_colors;
use crate::{Color, TerminalAppearance};
use aurea_terminal_runtime::TerminalColorScheme as S;

#[test]
fn aurea_follows_the_system_theme_and_the_others_override_the_canvas() {
    assert!(scheme_colors(S::Aurea).is_none());
    for scheme in [S::Campbell, S::SolarizedDark, S::SolarizedLight] {
        assert!(scheme_colors(scheme).is_some());
    }
}

#[test]
fn with_scheme_replaces_canvas_colours_but_not_chrome() {
    let base = TerminalAppearance::Dark.palette(true);
    assert_eq!(base.with_scheme(S::Aurea), base);
    let solar = base.with_scheme(S::SolarizedLight);
    assert_eq!(solar.terminal_background, Color::rgb(253, 246, 227));
    assert_eq!(solar.ansi[1], solar.terminal_red);
    assert_eq!(solar.titlebar, base.titlebar);
    assert_eq!(solar.accent, base.accent);
    assert_ne!(solar.terminal_selection_text, base.terminal_selection_text);
}

#[test]
fn every_scheme_keeps_text_readable_on_its_background() {
    fn luma(c: Color) -> i32 {
        (299 * i32::from(c.red) + 587 * i32::from(c.green) + 114 * i32::from(c.blue)) / 1000
    }
    for scheme in [S::Campbell, S::SolarizedDark, S::SolarizedLight] {
        let colors = scheme_colors(scheme).unwrap();
        let gap = (luma(colors.foreground) - luma(colors.background)).abs();
        assert!(gap > 60, "{scheme:?} foreground too close to background");
        let cursor_gap = (luma(colors.cursor) - luma(colors.background)).abs();
        assert!(cursor_gap > 60, "{scheme:?} cursor too faint");
    }
}
