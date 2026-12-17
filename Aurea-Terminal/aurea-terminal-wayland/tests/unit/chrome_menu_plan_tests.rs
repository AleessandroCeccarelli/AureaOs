use super::menu_row;
use crate::TerminalPalette;
use crate::chrome::MenuLayout;

#[test]
fn row_contains_every_menu_label_and_the_plus_button() {
    let cells = menu_row(&MenuLayout::compute(), 80, TerminalPalette::light());
    assert_eq!(cells.len(), 80);
    let text: String = cells.iter().map(|cell| cell.text.as_str()).collect();
    for label in ["File", "Edit", "View", "Tabs", "Help", "+"] {
        assert!(text.contains(label), "missing {label}");
    }
}
