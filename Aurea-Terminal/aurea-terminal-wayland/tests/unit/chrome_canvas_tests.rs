use super::Canvas;
use crate::Color;

fn pixel(bytes: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let offset = ((y * width + x) * 4) as usize;
    [bytes[offset + 2], bytes[offset + 1], bytes[offset]]
}

#[test]
fn fill_and_blend_write_opaque_pixels() {
    let mut bytes = vec![0u8; 10 * 10 * 4];
    let mut canvas = Canvas::new(&mut bytes, 10, 1);
    canvas.fill(2, 2, 3, 3, Color::rgb(10, 20, 30));
    canvas.blend(2, 2, Color::rgb(210, 220, 230), 128);
    assert_eq!(pixel(&bytes, 10, 3, 3), [10, 20, 30]);
    assert!(pixel(&bytes, 10, 2, 2)[0] > 100);
    assert_eq!(bytes[(2 * 10 + 3) * 4 + 3], 255);
}

#[test]
fn rounded_top_leaves_the_outer_corner_untouched() {
    let mut bytes = vec![0u8; 40 * 40 * 4];
    let mut canvas = Canvas::new(&mut bytes, 40, 1);
    canvas.fill_top_rounded((0, 0, 40, 40), 10, Color::rgb(255, 255, 255));
    assert_eq!(pixel(&bytes, 40, 0, 0), [0, 0, 0]);
    assert_eq!(pixel(&bytes, 40, 20, 0), [255, 255, 255]);
    assert_eq!(pixel(&bytes, 40, 0, 39), [255, 255, 255]);
}

#[test]
fn circle_covers_center_but_not_outside() {
    let mut bytes = vec![0u8; 40 * 40 * 4];
    let mut canvas = Canvas::new(&mut bytes, 40, 1);
    canvas.circle((20.0, 20.0), 8.0, 0.0, Color::rgb(255, 0, 0));
    assert_eq!(pixel(&bytes, 40, 20, 20), [255, 0, 0]);
    assert_eq!(pixel(&bytes, 40, 2, 2), [0, 0, 0]);
}

#[test]
fn scaled_canvas_fill_covers_device_pixels() {
    let mut bytes = vec![0u8; 20 * 20 * 4];
    let mut canvas = Canvas::new(&mut bytes, 20, 2);
    canvas.fill(1, 1, 2, 2, Color::rgb(9, 8, 7));
    assert_eq!(pixel(&bytes, 20, 2, 2), [9, 8, 7]);
    assert_eq!(pixel(&bytes, 20, 5, 5), [9, 8, 7]);
    assert_eq!(pixel(&bytes, 20, 6, 6), [0, 0, 0]);
}

#[test]
fn line_covers_its_path_and_not_far_pixels() {
    let mut bytes = vec![0u8; 20 * 20 * 4];
    let mut canvas = Canvas::new(&mut bytes, 20, 1);
    canvas.line((2.0, 10.0), (18.0, 10.0), 2.0, Color::rgb(255, 255, 255));
    let at = |x: usize, y: usize| bytes[(y * 20 + x) * 4 + 2];
    assert_eq!(at(10, 10), 255);
    assert_eq!(at(10, 3), 0);
    assert_eq!(at(10, 17), 0);
}
