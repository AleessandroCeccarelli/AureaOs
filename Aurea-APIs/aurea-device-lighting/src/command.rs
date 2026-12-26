// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Device Lighting
// Copyright (C) 2026 Alessandro Ceccarelli

//! Typed lighting requests, effects and reported state.

use crate::{DeviceLightingId, LightingZone, RgbColor};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingEffect {
    Static,
    Breathing { period_ms: u32 },
    SpectrumCycle { period_ms: u32 },
    Wave { period_ms: u32, direction: i8 },
    Reactive { decay_ms: u32 },
    ProviderDefined { effect_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingCommand {
    SetEnabled {
        enabled: bool,
    },
    SetBrightness {
        percent: u8,
    },
    SetColor {
        zone: LightingZone,
        color: RgbColor,
    },
    SetEffect {
        zone: Option<LightingZone>,
        effect: LightingEffect,
    },
    RestoreHardwareDefault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightingSnapshot {
    pub device: DeviceLightingId,
    pub enabled: Option<bool>,
    pub brightness_percent: Option<u8>,
    pub active_effect: Option<LightingEffect>,
}

/// Errors are provider-neutral; platform adapters may attach diagnostic detail
/// outside this public contract without exposing raw device paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingError {
    UnknownDevice,
    UnsupportedCapability,
    UnsupportedZone,
    InvalidBrightness,
    InvalidEffect,
    PermissionDenied,
    DeviceUnavailable,
    ProviderFailure,
}

impl LightingCommand {
    pub fn validate(&self) -> Result<(), LightingError> {
        match self {
            Self::SetBrightness { percent } if *percent > 100 => {
                Err(LightingError::InvalidBrightness)
            }
            Self::SetEffect { effect, .. } => match effect {
                LightingEffect::Breathing { period_ms }
                | LightingEffect::SpectrumCycle { period_ms }
                | LightingEffect::Wave { period_ms, .. }
                    if *period_ms == 0 =>
                {
                    Err(LightingError::InvalidEffect)
                }
                LightingEffect::Reactive { decay_ms } if *decay_ms == 0 => {
                    Err(LightingError::InvalidEffect)
                }
                _ => Ok(()),
            },
            _ => Ok(()),
        }
    }
}
