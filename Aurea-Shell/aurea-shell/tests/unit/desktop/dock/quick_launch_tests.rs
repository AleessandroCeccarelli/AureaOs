// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/quick_launch.rs.
use super::{MAX_QUICK_LAUNCH_ENTRIES, QuickLaunch, QuickLaunchApp};

fn installed(id: &str) -> QuickLaunchApp {
    QuickLaunchApp::installed(id).expect("valid catalog desktop-entry ID")
}

#[test]
fn default_pins_only_the_preinstalled_aurea_terminal() {
    assert_eq!(
        QuickLaunch::default().entries(),
        &[QuickLaunchApp::Terminal]
    );
}

#[test]
fn favorites_are_unique_and_limited_to_five_slots() {
    let mut favorites = QuickLaunch::default();
    let apps = [
        "org.example.Editor.desktop",
        "org.example.Files.desktop",
        "org.example.Browser.desktop",
        "org.example.Mail.desktop",
    ];
    assert!(!favorites.pin(QuickLaunchApp::Terminal));
    for id in apps {
        assert!(favorites.pin(installed(id)));
        assert!(!favorites.pin(installed(id)));
    }
    assert_eq!(favorites.entries().len(), MAX_QUICK_LAUNCH_ENTRIES);
}

#[test]
fn replacement_is_limited_to_an_existing_slot_and_rejects_duplicates() {
    let mut favorites = QuickLaunch::default();
    assert!(favorites.pin(installed("org.example.Editor.desktop")));
    assert!(!favorites.replace_slot(1, QuickLaunchApp::Terminal));
    assert!(!favorites.replace_slot(2, installed("org.example.Mail.desktop")));
    assert!(favorites.replace_slot(1, installed("org.example.Mail.desktop")));
    assert_eq!(
        favorites.desktop_entry_ids(),
        vec!["aurea-terminal.desktop", "org.example.Mail.desktop"]
    );
}

#[test]
fn repeated_pin_unpin_and_reorder_never_exceed_capacity_or_duplicate_entries() {
    let mut favorites = QuickLaunch::default();
    let candidates = [
        QuickLaunchApp::Terminal,
        installed("org.example.Editor.desktop"),
        installed("org.example.Files.desktop"),
        installed("org.example.Browser.desktop"),
        installed("org.example.Mail.desktop"),
    ];

    for step in 0..50_000_usize {
        let app = candidates[step % candidates.len()].clone();
        match step % 3 {
            0 => {
                let _ = favorites.pin(app);
            }
            1 => favorites.unpin(app),
            _ => {
                let _ = favorites.move_entry(app, step);
            }
        }

        assert!(favorites.entries().len() <= MAX_QUICK_LAUNCH_ENTRIES);
        for (index, entry) in favorites.entries().iter().enumerate() {
            assert!(!favorites.entries()[index + 1..].contains(entry));
        }
    }
}

#[test]
fn removing_a_favorite_does_not_change_other_entries() {
    let mut favorites = QuickLaunch::default();
    favorites.pin(installed("org.example.Editor.desktop"));
    favorites.pin(installed("org.example.Mail.desktop"));
    favorites.unpin(installed("org.example.Editor.desktop"));
    assert_eq!(
        favorites.entries(),
        &[
            QuickLaunchApp::Terminal,
            installed("org.example.Mail.desktop")
        ]
    );
}
