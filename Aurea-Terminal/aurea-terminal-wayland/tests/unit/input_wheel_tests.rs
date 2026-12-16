use super::WheelAccumulator;

#[test]
fn notches_scroll_three_rows_each() {
    let mut wheel = WheelAccumulator::default();
    assert_eq!(wheel.push_notches(120), 3);
    assert_eq!(wheel.push_notches(-240), -6);
}

#[test]
fn small_pixel_movements_accumulate_instead_of_being_lost() {
    let mut wheel = WheelAccumulator::default();
    let total: isize = (0..10).map(|_| wheel.push_pixels(4.0, 20)).sum();
    assert_eq!(total, 2);
}

#[test]
fn invalid_input_is_ignored() {
    let mut wheel = WheelAccumulator::default();
    assert_eq!(wheel.push_pixels(f64::NAN, 20), 0);
    assert_eq!(wheel.push_pixels(10.0, 0), 0);
}
