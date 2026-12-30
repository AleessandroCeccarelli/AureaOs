use super::UiFont;

#[test]
fn text_is_measured_and_drawn_proportionally() {
    let Ok(mut font) = UiFont::new(15.0) else {
        return; // the curated AureaOS font catalog is not installed here
    };
    assert!(font.measure("iiii") < font.measure("MMMM"));
    let fitted = font.fit("a very long tab title indeed", 60.0);
    assert!(fitted.ends_with('…') && font.measure(&fitted) <= 60.0);
    let (width, height) = (80u32, 30u32);
    let mut bytes = vec![255u8; (width * height * 4) as usize];
    font.draw(&mut bytes, width, (2.0, 20), "File", (0, 0, 0));
    assert!(bytes.chunks(4).any(|pixel| pixel[0] < 128));
}
