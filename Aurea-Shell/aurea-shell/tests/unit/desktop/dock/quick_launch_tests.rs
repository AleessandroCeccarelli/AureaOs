// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/quick_launch.rs.
use super::{MAX_QUICK_LAUNCH_ENTRIES, QuickLaunch, QuickLaunchApp};

    #[test]
    fn default_pins_only_the_preinstalled_aurea_terminal() {
        assert_eq!(
            QuickLaunch::default().entries(),
            &[QuickLaunchApp::Terminal]
        );
    }

    #[test]
    fn favorites_are_unique_and_limited_to_four_slots() {
        let mut favorites = QuickLaunch::default();
        assert!(!favorites.pin(QuickLaunchApp::Terminal));
        assert!(favorites.pin(QuickLaunchApp::Store));
        assert!(!favorites.pin(QuickLaunchApp::Store));
        assert!(favorites.pin(QuickLaunchApp::FileManager));
        assert!(favorites.pin(QuickLaunchApp::Browser));
        assert!(!favorites.pin(QuickLaunchApp::Mail));
        assert_eq!(favorites.entries().len(), MAX_QUICK_LAUNCH_ENTRIES);
    }

    #[test]
    fn repeated_pin_unpin_and_reorder_never_exceed_capacity_or_duplicate_entries() {
        let mut favorites = QuickLaunch::default();
        let candidates = [
            QuickLaunchApp::Terminal,
            QuickLaunchApp::Store,
            QuickLaunchApp::FileManager,
            QuickLaunchApp::Browser,
            QuickLaunchApp::Mail,
        ];

        for step in 0..50_000_usize {
            let app = candidates[step % candidates.len()];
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
        favorites.pin(QuickLaunchApp::Store);
        favorites.pin(QuickLaunchApp::Mail);
        favorites.unpin(QuickLaunchApp::Store);
        assert_eq!(
            favorites.entries(),
            &[QuickLaunchApp::Terminal, QuickLaunchApp::Mail]
        );
    }
