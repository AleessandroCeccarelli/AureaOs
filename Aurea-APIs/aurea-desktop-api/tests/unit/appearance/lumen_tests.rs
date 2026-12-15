// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/appearance/lumen.rs.
use super::{
        AmbientLightThresholds, LumenMode, LumenPreferences, LumenSchedule, LumenScheduleError,
    };

    #[test]
    fn automatic_is_the_default_mode_and_lumen_starts_disabled() {
        let preferences = LumenPreferences::default();
        assert_eq!(preferences.mode(), LumenMode::Automatic);
        assert!(!preferences.is_enabled());
    }

    #[test]
    fn schedule_supports_intervals_crossing_midnight() {
        let schedule = LumenSchedule::new(1_200, 360).unwrap();
        assert!(schedule.is_active_at(1_200));
        assert!(schedule.is_active_at(90));
        assert!(!schedule.is_active_at(360));
        assert!(!schedule.is_active_at(1_440));
    }

    #[test]
    fn schedule_rejects_invalid_and_empty_intervals() {
        assert_eq!(
            LumenSchedule::new(1_440, 60),
            Err(LumenScheduleError::TimeOutOfRange)
        );
        assert_eq!(
            LumenSchedule::new(600, 600),
            Err(LumenScheduleError::EmptyInterval)
        );
    }

    #[test]
    fn ambient_thresholds_require_a_hysteresis_band() {
        assert!(AmbientLightThresholds::new(80, 160).is_some());
        assert!(AmbientLightThresholds::new(160, 80).is_none());
        assert!(AmbientLightThresholds::new(80, 80).is_none());
    }

    #[test]
    fn preferences_are_changed_through_validated_accessors() {
        let mut preferences = LumenPreferences::default();
        preferences.set_enabled(true);
        preferences.set_mode(LumenMode::Schedule);
        preferences.set_schedule(LumenSchedule::new(300, 600).unwrap());
        preferences.set_ambient_thresholds(AmbientLightThresholds::new(40, 120).unwrap());
        assert!(preferences.is_enabled());
        assert_eq!(preferences.mode(), LumenMode::Schedule);
        assert_eq!(preferences.schedule().start_minute(), 300);
        assert_eq!(preferences.ambient_thresholds().brighter_than_lux(), 120);
    }

    #[test]
    fn warmth_is_clamped() {
        let mut preferences = LumenPreferences::default();
        preferences.set_warmth_percent(u8::MAX);
        assert_eq!(preferences.warmth_percent(), 100);
    }
