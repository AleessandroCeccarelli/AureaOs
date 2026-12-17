use super::paint_chrome;
use crate::TerminalPalette;
use crate::chrome::{CHROME_HEIGHT, CHROME_ROW_PX, IconCache, MenuLayout, TabLayout, TabSpec};

fn pixel(bytes: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let offset = ((y * width + x) * 4) as usize;
    [bytes[offset + 2], bytes[offset + 1], bytes[offset]]
}

#[test]
fn rows_use_theme_colors_and_active_tab_has_accent_underline() {
    let palette = TerminalPalette::light();
    let width = 600u32;
    let menu = MenuLayout::compute(|label| label.len() as f32 * 8.0);
    let tabs = [TabSpec {
        id: 1u64,
        title: "bash".into(),
        active: true,
    }];
    let layout = TabLayout::compute(&tabs, width as f32);
    let mut bytes = vec![0u8; (width * CHROME_HEIGHT * 4) as usize];
    paint_chrome(
        &mut bytes,
        (width, 1),
        palette,
        &menu,
        &layout,
        None,
        &mut IconCache::default(),
    );

    let rgb = |c: crate::Color| [c.red, c.green, c.blue];
    assert_eq!(pixel(&bytes, width, width - 5, 5), rgb(palette.toolbar));
    assert_eq!(
        pixel(&bytes, width, width - 5, CHROME_ROW_PX + 10),
        rgb(palette.tab_strip)
    );
    let slot = &layout.slots[0];
    let x = (slot.left + slot.right) as u32 / 2;
    assert_eq!(
        pixel(&bytes, width, x, CHROME_HEIGHT - 1),
        rgb(palette.accent)
    );
    // The active tab body is the window surface color.
    assert_eq!(
        pixel(&bytes, width, x, CHROME_ROW_PX + 8),
        rgb(palette.tab_active)
    );
}

#[test]
fn chrome_at_scale_two_fills_double_height() {
    let palette = TerminalPalette::light();
    let width = 600u32;
    let menu = MenuLayout::compute(|label| label.len() as f32 * 8.0);
    let tabs: [TabSpec<u64>; 0] = [];
    let layout = TabLayout::compute(&tabs, (width / 2) as f32);
    let mut bytes = vec![0u8; (width * CHROME_HEIGHT * 2 * 4) as usize];
    paint_chrome(
        &mut bytes,
        (width, 2),
        palette,
        &menu,
        &layout,
        None,
        &mut IconCache::default(),
    );
    let rgb = |c: crate::Color| [c.red, c.green, c.blue];
    assert_eq!(pixel(&bytes, width, width - 5, 5), rgb(palette.toolbar));
    assert_eq!(
        pixel(&bytes, width, width - 5, CHROME_ROW_PX * 2 + 10),
        rgb(palette.tab_strip)
    );
}
