// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Device-scoped, capability-neutral pen preferences.

/// A normalized cubic-Bezier pressure response curve.
///
/// The endpoints are fixed at (0, 0) and (1, 1). The two control points are
/// stored as normalized x/y pairs. Monotonic coordinates make the curve
/// invertible and prevent pressure from moving backwards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenPressureCurve {
    control_1: [f64; 2],
    control_2: [f64; 2],
}

impl PenPressureCurve {
    pub const LINEAR: Self = Self {
        control_1: [0.0, 0.0],
        control_2: [1.0, 1.0],
    };

    pub fn new(control_1: [f64; 2], control_2: [f64; 2]) -> Result<Self, PenSettingsError> {
        if !control_1
            .iter()
            .chain(control_2.iter())
            .all(|v| v.is_finite())
        {
            return Err(PenSettingsError::NonFiniteValue);
        }
        let [x1, y1] = control_1;
        let [x2, y2] = control_2;
        if !(0.0..=1.0).contains(&x1)
            || !(0.0..=1.0).contains(&y1)
            || !(0.0..=1.0).contains(&x2)
            || !(0.0..=1.0).contains(&y2)
            || x1 > x2
            || y1 > y2
        {
            return Err(PenSettingsError::InvalidPressureCurve);
        }
        Ok(Self {
            control_1,
            control_2,
        })
    }

    pub fn control_points(self) -> ([f64; 2], [f64; 2]) {
        (self.control_1, self.control_2)
    }

    /// Maps raw normalized pressure through the configured response curve.
    /// Non-finite input is rejected rather than leaking NaN into rendering.
    pub fn apply(self, pressure: f64) -> Option<f64> {
        if !pressure.is_finite() {
            return None;
        }
        let target = pressure.clamp(0.0, 1.0);
        // Preserve exact endpoints and avoid numerical drift for the default
        // linear curve; this path runs for every native pen sample.
        if target == 0.0 || target == 1.0 || self == Self::LINEAR {
            return Some(target);
        }
        let [x1, y1] = self.control_1;
        let [x2, y2] = self.control_2;
        let bezier = |t: f64, a: f64, b: f64| {
            let one_minus = 1.0 - t;
            3.0 * one_minus * one_minus * t * a + 3.0 * one_minus * t * t * b + t * t * t
        };

        // Binary-search the Bezier parameter by its x coordinate. Fixed
        // iteration count keeps this deterministic and bounded per sample.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..24 {
            let middle = (low + high) * 0.5;
            if bezier(middle, x1, x2) < target {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(bezier((low + high) * 0.5, y1, y2).clamp(0.0, 1.0))
    }
}

/// Semantic action assigned to a pen tip, barrel button or eraser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PenButtonAction {
    #[default]
    PrimaryClick,
    SecondaryClick,
    MiddleClick,
    Undo,
    Redo,
    Eraser,
    Disabled,
}

/// User preferences for one physical pen/tablet identity.
///
/// Hardware capabilities are deliberately not encoded here: a preference
/// never makes an unsupported axis or button appear to exist.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenSettings {
    pressure_curve: PenPressureCurve,
    tip_action: PenButtonAction,
    barrel_button_1: PenButtonAction,
    barrel_button_2: PenButtonAction,
    eraser_action: PenButtonAction,
}

impl Default for PenSettings {
    fn default() -> Self {
        Self {
            pressure_curve: PenPressureCurve::LINEAR,
            tip_action: PenButtonAction::PrimaryClick,
            barrel_button_1: PenButtonAction::SecondaryClick,
            // Middle-click is retained as a configurable future action, but the
            // desktop semantic router does not implement it yet. Keep the
            // default inert rather than advertising an action that does nothing.
            barrel_button_2: PenButtonAction::Disabled,
            eraser_action: PenButtonAction::Eraser,
        }
    }
}

impl PenSettings {
    pub fn new(
        pressure_curve: PenPressureCurve,
        tip_action: PenButtonAction,
        barrel_button_1: PenButtonAction,
        barrel_button_2: PenButtonAction,
        eraser_action: PenButtonAction,
    ) -> Self {
        Self {
            pressure_curve,
            tip_action,
            barrel_button_1,
            barrel_button_2,
            eraser_action,
        }
    }

    pub fn pressure_curve(self) -> PenPressureCurve {
        self.pressure_curve
    }
    pub fn tip_action(self) -> PenButtonAction {
        self.tip_action
    }
    pub fn barrel_button_1(self) -> PenButtonAction {
        self.barrel_button_1
    }
    pub fn barrel_button_2(self) -> PenButtonAction {
        self.barrel_button_2
    }
    pub fn eraser_action(self) -> PenButtonAction {
        self.eraser_action
    }
}

/// Invalid pen preference data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PenSettingsError {
    NonFiniteValue,
    InvalidPressureCurve,
}
