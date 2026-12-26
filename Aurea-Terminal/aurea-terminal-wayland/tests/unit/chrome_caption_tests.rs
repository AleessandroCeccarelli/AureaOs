use super::{CAPTION_BUTTON_WIDTH, CaptionButton, CaptionLayout};

#[test]
fn controls_sit_flush_right_in_the_documented_order() {
    let layout = CaptionLayout::compute(1000);
    let (min_left, min_right) = layout.span(CaptionButton::Minimize);
    let (_, max_right) = layout.span(CaptionButton::Maximize);
    let (close_left, close_right) = layout.span(CaptionButton::Close);
    assert_eq!(close_right, 1000.0);
    assert_eq!(max_right, close_left);
    assert_eq!(layout.span(CaptionButton::Maximize).0, min_right);
    assert_eq!(layout.left(), min_left);
    assert_eq!(close_right - close_left, CAPTION_BUTTON_WIDTH);
}

#[test]
fn hit_testing_maps_points_to_controls() {
    let layout = CaptionLayout::compute(1000);
    assert_eq!(layout.hit(999.0, 10.0), Some(CaptionButton::Close));
    assert_eq!(layout.hit(910.0, 10.0), Some(CaptionButton::Maximize));
    assert_eq!(
        layout.hit(layout.left() + 1.0, 0.0),
        Some(CaptionButton::Minimize)
    );
    assert_eq!(layout.hit(layout.left() - 1.0, 10.0), None);
    assert_eq!(layout.hit(999.0, 46.0), None);
    assert_eq!(layout.hit(999.0, -1.0), None);
}
