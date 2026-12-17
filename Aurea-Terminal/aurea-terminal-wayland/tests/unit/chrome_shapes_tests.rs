use super::decorate_chrome;
use crate::TerminalPalette;
use crate::chrome::{CHROME_HEIGHT, CHROME_ROW_PX, TabLayout, TabSpec};

fn pixel(bytes: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let offset = ((y * width + x) * 4) as usize;
    [bytes[offset + 2], bytes[offset + 1], bytes[offset]]
}

#[test]
fn active_tab_gets_accent_underline_and_rounded_corners() {
    let palette = TerminalPalette::light();
    let tabs = [TabSpec {
        id: 1u64,
        title: "bash".into(),
        active: true,
    }];
    let layout = TabLayout::compute(&tabs, 40);
    let (width, cell) = (400u32, 10u32);
    let mut bytes = vec![0u8; (width * CHROME_HEIGHT * 4) as usize];
    decorate_chrome(&mut bytes, width, cell, &layout, palette);
    let slot = &layout.slots[0];
    let x = slot.start as u32 * cell;
    let accent = [
        palette.accent.red,
        palette.accent.green,
        palette.accent.blue,
    ];
    assert_eq!(pixel(&bytes, width, x + 20, CHROME_HEIGHT - 1), accent);
    let strip = [
        palette.tab_strip.red,
        palette.tab_strip.green,
        palette.tab_strip.blue,
    ];
    assert_eq!(pixel(&bytes, width, x, CHROME_ROW_PX), strip);
    assert_ne!(pixel(&bytes, width, x + 20, CHROME_ROW_PX + 10), accent);
}
