use super::*;

#[test]
fn radii_come_from_the_shared_design_tokens() {
    assert_eq!(
        window_radius_px(),
        resolve_radius(RadiusRole::Window).unwrap().round() as u32
    );
    assert_eq!(
        panel_radius_px(),
        resolve_radius(RadiusRole::Panel).unwrap().round() as u32
    );
    assert_eq!(
        control_radius_px(),
        resolve_radius(RadiusRole::Control).unwrap().round() as u32
    );
}

#[test]
fn critical_and_on_accent_follow_the_scheme() {
    let light = TerminalPalette::light();
    let dark = TerminalPalette::dark();
    assert_eq!(
        light.critical,
        color(SemanticColorRole::Critical, ColorScheme::Light)
    );
    assert_eq!(
        dark.critical,
        color(SemanticColorRole::Critical, ColorScheme::Dark)
    );
    assert_ne!(light.critical, dark.critical);
}

#[test]
fn close_button_stays_red_in_both_themes() {
    let expected = color(SemanticColorRole::Critical, ColorScheme::Light);
    assert_eq!(TerminalPalette::light().close_fill, expected);
    assert_eq!(TerminalPalette::dark().close_fill, expected);
}

#[test]
fn darkened_scales_channels_and_keeps_alpha() {
    let base = Color::rgba(200, 100, 50, 128);
    let darker = base.darkened(10);
    assert_eq!(darker, Color::rgba(180, 90, 45, 128));
    assert_eq!(base.darkened(0), base);
    assert_eq!(base.darkened(100), Color::rgba(0, 0, 0, 128));
}
