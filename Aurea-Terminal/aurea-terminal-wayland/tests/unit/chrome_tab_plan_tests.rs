use super::tab_row;
use crate::TerminalPalette;
use crate::chrome::{TabLayout, TabSpec};

fn row(title: &str, active: bool) -> String {
    let tabs = vec![TabSpec {
        id: 1u64,
        title: title.into(),
        active,
    }];
    let layout = TabLayout::compute(&tabs, 60);
    let cells = tab_row(&layout, 60, TerminalPalette::dark());
    assert_eq!(cells.len(), 60);
    cells.iter().map(|cell| cell.text.as_str()).collect()
}

#[test]
fn row_shows_title_and_close_button() {
    let text = row("bash", true);
    assert!(text.contains("bash"));
    assert!(text.contains('×'));
}

#[test]
fn long_titles_are_truncated_with_ellipsis() {
    assert!(row("a-very-long-working-directory-name", false).contains('…'));
}
