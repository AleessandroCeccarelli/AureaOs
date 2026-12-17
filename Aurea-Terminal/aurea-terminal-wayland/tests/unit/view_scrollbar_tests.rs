use super::thumb_rect;

#[test]
fn nothing_to_scroll_shows_no_thumb() {
    assert_eq!(thumb_rect((50, 450), (0, 30, 30)), None);
    assert_eq!(thumb_rect((50, 450), (0, 30, 10)), None);
}

#[test]
fn thumb_tracks_the_viewport_from_top_to_bottom() {
    let track = (100, 500);
    let top = thumb_rect(track, (0, 25, 100)).unwrap();
    let bottom = thumb_rect(track, (75, 25, 100)).unwrap();
    assert_eq!(top.0, 100);
    assert_eq!(bottom.0 + bottom.1, 500);
    assert!(top.1 >= 28);
}

#[test]
fn huge_scrollback_keeps_a_grabbable_thumb() {
    let (_, height) = thumb_rect((0, 400), (0, 30, 1_000_000)).unwrap();
    assert_eq!(height, 28);
}
