use super::{IconCache, rasterize};
use crate::chrome::icon_source::ChromeIcon;

#[test]
fn every_chrome_icon_rasterizes_with_visible_pixels() {
    for icon in [
        ChromeIcon::NewTab,
        ChromeIcon::CloseTab,
        ChromeIcon::Terminal,
    ] {
        let pixels = rasterize(icon.svg(), 20).expect("svg renders");
        assert_eq!(pixels.len(), 20 * 20 * 4);
        assert!(
            pixels.chunks(4).any(|pixel| pixel[3] > 0),
            "{icon:?} is blank"
        );
    }
}

#[test]
fn cache_returns_the_same_raster_twice() {
    let mut cache = IconCache::default();
    let first = cache.get(ChromeIcon::NewTab, 16).map(<[u8]>::to_vec);
    assert!(first.is_some());
    assert_eq!(cache.get(ChromeIcon::NewTab, 16).map(<[u8]>::to_vec), first);
}
