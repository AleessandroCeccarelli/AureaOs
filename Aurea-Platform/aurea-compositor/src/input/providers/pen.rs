// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pen and tablet-pad samples preserving tool-specific axes and controls.
//!
//! Values are kept in the backend's native units. Conversion, capability
//! validation and user-facing policy belong to the tablet service, not to
//! this provider adapter.

/// One decoded pen-axis update.
///
/// Each axis is optional because tablet protocols report only the axes that
/// changed in a particular event. `None` means "not present in this update",
/// not zero and not unsupported. Device/tool capability descriptors remain
/// the authority for deciding which controls can be configured.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PenAxes {
    /// Normalized pressure, when reported by the backend.
    pub pressure: Option<f64>,
    /// Normalized distance from the tablet surface, when reported.
    pub distance: Option<f64>,
    /// Pen inclination components, in the backend's documented units.
    pub tilt_x: Option<f64>,
    pub tilt_y: Option<f64>,
    /// Tool rotation, in the backend's documented units.
    pub rotation: Option<f64>,
    /// Optional airbrush slider position.
    pub slider: Option<f64>,
    /// Optional wheel position or delta, as reported by the backend.
    pub wheel: Option<f64>,
}

/// Pen input after tablet-tool event decoding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PenSample {
    Proximity { in_range: bool },
    Motion { x: f64, y: f64 },
    Tip { pressed: bool },
    BarrelButton { button: u32, pressed: bool },
    Axes(PenAxes),
}

/// Origin reported for a tablet-pad ring or strip interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabletPadAxisSource {
    /// libinput could not identify the interaction source.
    Unknown,
    /// The control is being manipulated by a finger.
    Finger,
}

/// Backend-neutral samples emitted by a physical tablet pad.
///
/// These events are distinct from pen barrel buttons: pad controls can be
/// operated while the pen is away from the tablet and retain their physical
/// control identity, mode group, mode and source timestamp.
///
/// Ring and strip positions deliberately retain libinput's terminating value
/// (-1.0). Consumers must not clamp it to the normal range: it marks the end
/// of a finger interaction and is useful for gesture completion semantics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TabletPadSample {
    /// A sequentially numbered physical pad button changed state.
    Button {
        button: u32,
        pressed: bool,
        mode_group: u32,
        mode: u32,
        time_usec: u64,
    },
    /// A semantic Linux input key exposed by the pad.
    Key {
        key: u32,
        pressed: bool,
        mode_group: u32,
        mode: u32,
        time_usec: u64,
    },
    /// A ring reported a new position or terminated an interaction.
    Ring {
        ring: u32,
        position: f64,
        source: TabletPadAxisSource,
        mode_group: u32,
        mode: u32,
        time_usec: u64,
    },
    /// A strip reported a new position or terminated an interaction.
    Strip {
        strip: u32,
        position: f64,
        source: TabletPadAxisSource,
        mode_group: u32,
        mode: u32,
        time_usec: u64,
    },
}
