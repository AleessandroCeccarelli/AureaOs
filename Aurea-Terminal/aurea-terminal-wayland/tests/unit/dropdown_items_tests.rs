use aurea_terminal_runtime::{TerminalCommand, TerminalShortcutMap};

use super::{DropdownAction, DropdownEntry, entries_for};
use crate::MenuGroup;

#[test]
fn every_group_has_content_and_commands_carry_shortcut_hints() {
    let map = TerminalShortcutMap::default();
    for group in MenuGroup::ORDERED {
        assert!(!entries_for(group, &map).is_empty(), "{group:?} is empty");
    }
    let file = entries_for(MenuGroup::File, &map);
    assert!(matches!(
        &file[0],
        DropdownEntry::Item { action: DropdownAction::Command(TerminalCommand::NewTab), shortcut: Some(hint), .. } if hint == "Ctrl+Shift+T"
    ));
}

#[test]
fn every_terminal_command_is_reachable_from_some_menu() {
    let map = TerminalShortcutMap::default();
    let reachable: Vec<TerminalCommand> = MenuGroup::ORDERED
        .iter()
        .flat_map(|group| entries_for(*group, &map))
        .filter_map(|entry| match entry {
            DropdownEntry::Item {
                action: DropdownAction::Command(command),
                ..
            } => Some(command),
            _ => None,
        })
        .collect();
    for descriptor in aurea_terminal_runtime::TERMINAL_COMMANDS {
        assert!(
            reachable.contains(&descriptor.command),
            "{:?} has no menu item",
            descriptor.command
        );
    }
}
