use super::flatten;
use crate::Color;

#[test]
fn opaque_colors_win_and_transparent_ones_vanish() {
    let background = Color::rgb(10, 20, 30);
    let top = Color::rgb(200, 100, 50);
    assert_eq!(flatten(top, background), top);
    assert_eq!(
        flatten(Color::rgba(200, 100, 50, 0), background),
        background
    );
}

#[test]
fn half_alpha_averages_the_channels() {
    let result = flatten(Color::rgba(100, 100, 100, 128), Color::rgb(0, 0, 0));
    assert!((49..=51).contains(&result.red));
}
