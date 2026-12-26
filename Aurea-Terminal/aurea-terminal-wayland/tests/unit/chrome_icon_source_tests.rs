use aurea_human_interfaces::symbols::{SymbolName, SymbolVariant};

use super::ChromeIcon;

#[test]
fn symbol_sources_match_the_human_interfaces_catalog() {
    let add = SymbolName::Add.source(SymbolVariant::Regular).source_path;
    let close = SymbolName::WindowClose
        .source(SymbolVariant::Regular)
        .source_path;
    assert!(add.ends_with("ic_fluent_add_24_regular.svg"));
    assert!(close.ends_with("ic_fluent_dismiss_24_regular.svg"));
    assert!(ChromeIcon::NewTab.svg().contains("<svg"));
    assert!(ChromeIcon::CloseTab.svg().contains("<svg"));
    assert!(ChromeIcon::Terminal.svg().contains("Aurea Terminal"));
}

#[test]
fn only_symbols_are_tinted() {
    assert!(ChromeIcon::NewTab.is_tinted());
    assert!(!ChromeIcon::Terminal.is_tinted());
}

#[test]
fn window_control_symbols_are_embedded_and_tinted() {
    for icon in [
        ChromeIcon::Minimize,
        ChromeIcon::Maximize,
        ChromeIcon::Restore,
    ] {
        assert!(icon.svg().contains("<svg"));
        assert!(icon.is_tinted());
    }
}
