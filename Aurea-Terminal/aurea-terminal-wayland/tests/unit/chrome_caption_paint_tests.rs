use super::{CaptionInteraction, paint_caption};
use crate::TerminalPalette;
use crate::chrome::{CaptionButton, CaptionLayout, IconCache};

fn frame(interaction: CaptionInteraction) -> Vec<u8> {
    let palette = TerminalPalette::light();
    let (width, height) = (400u32, 46u32);
    let mut bytes = vec![0u8; (width * height * 4) as usize];
    for pixel in bytes.chunks_mut(4) {
        pixel.copy_from_slice(&[0x20, 0x20, 0x20, 0xff]);
    }
    paint_caption(
        &mut bytes,
        (width, 1),
        palette,
        interaction,
        &mut IconCache::default(),
    );
    bytes
}

fn pixel(bytes: &[u8], x: u32, y: u32) -> [u8; 4] {
    let offset = ((y * 400 + x) * 4) as usize;
    bytes[offset..offset + 4].try_into().unwrap()
}

#[test]
fn a_hovered_close_button_turns_red() {
    let layout = CaptionLayout::compute(400);
    let (left, _) = layout.span(CaptionButton::Close);
    let idle = frame(CaptionInteraction::default());
    let hovered = frame(CaptionInteraction {
        hovered: Some(CaptionButton::Close),
        ..CaptionInteraction::default()
    });
    let probe = (left as u32 + 2, 2);
    assert_ne!(
        pixel(&idle, probe.0, probe.1),
        pixel(&hovered, probe.0, probe.1)
    );
    // Blue, green, red, alpha: red dominates.
    let red = pixel(&hovered, probe.0, probe.1);
    assert!(red[2] > 150 && red[1] < 80);
}

#[test]
fn restore_and_maximize_icons_differ() {
    let normal = frame(CaptionInteraction::default());
    let maximized = frame(CaptionInteraction {
        maximized: true,
        ..CaptionInteraction::default()
    });
    assert_ne!(normal, maximized);
}
