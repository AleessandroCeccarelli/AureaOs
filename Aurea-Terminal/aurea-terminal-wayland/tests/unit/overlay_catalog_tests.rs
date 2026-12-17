use aurea_terminal_runtime::TERMINAL_COMMANDS;

use super::palette_entries;

#[test]
fn every_catalog_command_has_a_palette_row() {
    let entries = palette_entries();
    assert_eq!(entries.len(), TERMINAL_COMMANDS.len());
    for (entry, descriptor) in entries.iter().zip(TERMINAL_COMMANDS.iter()) {
        assert_eq!(entry.command, descriptor.command);
        assert!(!entry.label.is_empty() && !entry.group.is_empty());
    }
}
