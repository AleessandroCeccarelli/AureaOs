// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Detects deliberate alternating pointer motion to locate the cursor.

use std::collections::HashMap;

use aurea_desktop_api::input::InputDeviceId;

const WINDOW_MS: u32 = 650;
const MIN_REVERSALS: u8 = 3;
const MIN_DISTANCE: f64 = 180.0;
const MAX_GAP_MS: u32 = 180;
const MIN_AXIS_DELTA: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseMotionDelta {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy)]
struct MotionSample {
    time_ms: u32,
    dx: f64,
    dy: f64,
}

/// Stateful detector. Feed it unaccelerated physical device deltas.
#[derive(Debug, Default)]
pub struct MouseShakeDetector {
    samples: Vec<MotionSample>,
}

impl MouseShakeDetector {
    pub fn update(&mut self, delta: MouseMotionDelta, time_ms: u32) -> bool {
        if !delta.x.is_finite() || !delta.y.is_finite() {
            self.reset();
            return false;
        }
        if delta.x.abs() + delta.y.abs() < MIN_AXIS_DELTA {
            self.prune(time_ms);
            return false;
        }
        self.samples.push(MotionSample {
            time_ms,
            dx: delta.x,
            dy: delta.y,
        });
        self.prune(time_ms);

        let horizontal = self
            .samples
            .iter()
            .map(|sample| sample.dx.abs())
            .sum::<f64>();
        let vertical = self
            .samples
            .iter()
            .map(|sample| sample.dy.abs())
            .sum::<f64>();
        let horizontal_axis = horizontal >= vertical;
        let mut reversals = 0_u8;
        let mut distance = 0.0;
        let mut previous_sign = 0_i8;
        let mut previous_time = None;

        for sample in &self.samples {
            let axis_delta = if horizontal_axis {
                sample.dx
            } else {
                sample.dy
            };
            if let Some(last_time) = previous_time
                && sample.time_ms.wrapping_sub(last_time) > MAX_GAP_MS
            {
                reversals = 0;
                distance = 0.0;
                previous_sign = 0;
            }
            if axis_delta.abs() >= MIN_AXIS_DELTA {
                let sign = if axis_delta > 0.0 { 1 } else { -1 };
                if previous_sign != 0 && sign != previous_sign {
                    reversals = reversals.saturating_add(1);
                }
                previous_sign = sign;
            }
            previous_time = Some(sample.time_ms);
            distance += sample.dx.hypot(sample.dy);
        }
        if reversals >= MIN_REVERSALS && distance >= MIN_DISTANCE {
            self.reset();
            return true;
        }
        false
    }

    pub fn reset(&mut self) {
        self.samples.clear();
    }

    fn prune(&mut self, now_ms: u32) {
        self.samples
            .retain(|sample| now_ms.wrapping_sub(sample.time_ms) <= WINDOW_MS);
    }
}

/// Maintains isolated shake histories for each physical mouse.
#[derive(Debug, Default)]
pub struct MouseShakeManager {
    detectors: HashMap<InputDeviceId, MouseShakeDetector>,
}

impl MouseShakeManager {
    pub fn update(&mut self, device: InputDeviceId, delta: MouseMotionDelta, time_ms: u32) -> bool {
        self.detectors
            .entry(device)
            .or_default()
            .update(delta, time_ms)
    }

    pub fn remove(&mut self, device: InputDeviceId) -> bool {
        self.detectors.remove(&device).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delta(x: f64, y: f64) -> MouseMotionDelta {
        MouseMotionDelta { x, y }
    }

    #[test]
    fn detects_deliberate_alternating_shake_once() {
        let mut detector = MouseShakeDetector::default();
        let mut detected = false;
        for (time, x) in [(0, 70.0), (60, -70.0), (120, 70.0), (180, -70.0)] {
            detected |= detector.update(delta(x, 0.0), time);
        }
        assert!(detected);
        assert!(!detector.update(delta(1.0, 0.0), 190));
    }

    #[test]
    fn ignores_one_direction_and_axis_changes() {
        let mut detector = MouseShakeDetector::default();
        for (time, x) in [(0, 60.0), (50, 60.0), (100, 60.0), (150, 60.0)] {
            assert!(!detector.update(delta(x, 0.0), time));
        }
        let mut detector = MouseShakeDetector::default();
        for (time, x, y) in [
            (0, 70.0, 0.0),
            (60, 0.0, -70.0),
            (120, -70.0, 0.0),
            (180, 0.0, 70.0),
            (240, 70.0, 0.0),
            (300, 0.0, -70.0),
        ] {
            assert!(!detector.update(delta(x, y), time));
        }
    }

    #[test]
    fn detects_across_timestamp_wraparound() {
        let mut detector = MouseShakeDetector::default();
        let start = u32::MAX - 100;
        for (offset, x) in [(0, 70.0), (60, -70.0), (120, 70.0), (180, -70.0)] {
            assert_eq!(
                detector.update(delta(x, 0.0), start.wrapping_add(offset)),
                offset == 180
            );
        }
    }

    #[test]
    fn histories_are_isolated_and_removed_per_device() {
        let mut manager = MouseShakeManager::default();
        let first = InputDeviceId(1);
        let second = InputDeviceId(2);
        for (time, a, b) in [
            (0, 70.0, -70.0),
            (60, 70.0, -70.0),
            (120, 70.0, -70.0),
            (180, 70.0, -70.0),
        ] {
            assert!(!manager.update(first, delta(a, 0.0), time));
            assert!(!manager.update(second, delta(b, 0.0), time));
        }
        assert!(manager.remove(first));
        assert!(!manager.remove(first));
    }

    #[test]
    fn ignores_non_finite_motion_and_resets_history() {
        let mut detector = MouseShakeDetector::default();
        assert!(!detector.update(delta(f64::NAN, 0.0), 0));
        assert!(!detector.update(delta(70.0, 0.0), 10));
    }
}
