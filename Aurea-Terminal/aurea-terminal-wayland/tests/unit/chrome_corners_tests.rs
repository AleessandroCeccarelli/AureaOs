use super::round_corners;

fn opaque(width: u32, height: u32) -> Vec<u8> {
    vec![255; (width * height * 4) as usize]
}

fn alpha(bytes: &[u8], width: u32, x: u32, y: u32) -> u8 {
    bytes[((y * width + x) * 4 + 3) as usize]
}

#[test]
fn the_outermost_pixel_of_every_corner_becomes_transparent() {
    let (w, h) = (40, 30);
    let mut bytes = opaque(w, h);
    round_corners(&mut bytes, (w, h), 8);
    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        assert_eq!(alpha(&bytes, w, x, y), 0);
    }
}

#[test]
fn edges_and_the_middle_stay_opaque() {
    let (w, h) = (40, 30);
    let mut bytes = opaque(w, h);
    round_corners(&mut bytes, (w, h), 8);
    assert_eq!(alpha(&bytes, w, 20, 0), 255);
    assert_eq!(alpha(&bytes, w, 0, 15), 255);
    assert_eq!(alpha(&bytes, w, 20, 15), 255);
    assert_eq!(alpha(&bytes, w, 8, 8), 255);
}

#[test]
fn the_curve_is_anti_aliased_and_premultiplied() {
    let (w, h) = (40, 30);
    let mut bytes = opaque(w, h);
    round_corners(&mut bytes, (w, h), 8);
    let partial = (0..8)
        .flat_map(|y| (0..8).map(move |x| (x, y)))
        .map(|(x, y)| alpha(&bytes, w, x, y))
        .any(|value| value > 0 && value < 255);
    assert!(partial);
    for pixel in bytes.chunks(4) {
        assert!(pixel[0] <= pixel[3] || pixel[3] == 255);
    }
}

#[test]
fn a_zero_radius_or_tiny_buffer_changes_nothing() {
    let mut bytes = opaque(4, 4);
    round_corners(&mut bytes, (4, 4), 0);
    assert!(bytes.iter().all(|&byte| byte == 255));
    let mut short = vec![255; 8];
    round_corners(&mut short, (4, 4), 2);
    assert!(short.iter().all(|&byte| byte == 255));
}
