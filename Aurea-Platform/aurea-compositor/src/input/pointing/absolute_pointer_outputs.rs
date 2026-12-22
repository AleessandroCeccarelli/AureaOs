// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compositor type binding for the hardware-neutral absolute-device map.

use crate::output::OutputId;
use aurea_desktop_api::input::InputDeviceId;

pub type AbsolutePointerOutputMap = aurea_input::AbsoluteDeviceOutputMap<OutputId>;

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/absolute_pointer_outputs_tests.rs"]
mod tests;
