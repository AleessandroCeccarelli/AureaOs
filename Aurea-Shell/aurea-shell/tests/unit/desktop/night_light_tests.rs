// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/night_light.rs.
use super::{NightLightMode, NightLightSchedule, NightLightScheduleError, NightLightState};

    #[test]
    fn schedule_rejects_invalid_and_empty_intervals() {
        assert_eq!(
            NightLightSchedule::new(1_440, 60),
            Err(NightLightScheduleError::TimeOutOfRange)
        );
        assert_eq!(
            NightLightSchedule::new(600, 600),
            Err(NightLightScheduleError::EmptyInterval)
        );
    }

    #[test]
    fn schedule_supports_intervals_crossing_midnight() {
        let schedule = NightLightSchedule::new(1_200, 360).unwrap();
        assert!(schedule.is_active_at(1_200));
        assert!(schedule.is_active_at(90));
        assert!(!schedule.is_active_at(360));
        assert!(!schedule.is_active_at(800));
        assert!(!schedule.is_active_at(1_440));
    }

    #[test]
    fn disabled_night_light_never_changes_the_output() {
        let mut state = NightLightState::default();
        state.set_strength_percent(80);
        assert!(state.display_adjustment(true).is_neutral());
    }

    #[test]
    fn manual_mode_applies_selected_strength() {
        let mut state = NightLightState::default();
        state.set_enabled(true);
        state.set_strength_percent(72);
        assert_eq!(state.display_adjustment(false).warmth_percent(), 72);
    }

    #[test]
    fn scheduled_modes_respect_scheduler_decision() {
        let mut state = NightLightState::default();
        state.set_enabled(true);
        state.set_mode(NightLightMode::CustomSchedule);
        assert!(state.display_adjustment(false).is_neutral());
        assert_eq!(state.display_adjustment(true).warmth_percent(), 50);
        state.set_mode(NightLightMode::SunsetToSunrise);
        assert!(state.display_adjustment(false).is_neutral());
    }

    #[test]
    fn strength_is_clamped_by_the_shared_api() {
        let mut state = NightLightState::default();
        state.set_strength_percent(u8::MAX);
        assert_eq!(state.strength_percent(), 100);
    }

    #[test]
    fn shell_adapter_uses_the_shared_lumen_schedule_and_preferences() {
        let mut state = NightLightState::default();
        let schedule = NightLightSchedule::new(300, 600).unwrap();
        state.set_schedule(schedule);
        state.set_enabled(true);

        assert_eq!(state.schedule(), schedule);
        assert!(state.lumen_preferences().is_enabled());
    }
