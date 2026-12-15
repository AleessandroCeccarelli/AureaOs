// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-core/src/size.rs.
use super::{DEFAULT_COLUMNS, DEFAULT_ROWS, TerminalSize};

    #[test]
    fn default_grid_is_eighty_by_twenty_four_without_pixel_metrics() {
        let size = TerminalSize::default();
        assert_eq!(size.rows(), DEFAULT_ROWS);
        assert_eq!(size.columns(), DEFAULT_COLUMNS);
        assert_eq!(size.pixel_width(), 0);
        assert_eq!(size.pixel_height(), 0);
    }

    #[test]
    fn dimensions_reject_an_empty_character_grid() {
        assert!(TerminalSize::new(0, 80, 800, 600).is_none());
        assert!(TerminalSize::new(24, 0, 800, 600).is_none());
    }

    #[test]
    fn dimensions_preserve_pixel_metrics() {
        let size = TerminalSize::new(40, 120, 1440, 900).unwrap();
        assert_eq!(size.pixel_width(), 1440);
        assert_eq!(size.pixel_height(), 900);
    }
