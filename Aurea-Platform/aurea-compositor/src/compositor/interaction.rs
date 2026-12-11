// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! interaction operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn interaction_engine(&self) -> &InteractionEngine {
        &self.interaction_engine
    }

    /// Replaces the default desktop gesture bindings.
    pub fn set_gesture_profile(&mut self, profile: GestureProfile) {
        self.interaction_engine.set_profile(profile);
    }
}
