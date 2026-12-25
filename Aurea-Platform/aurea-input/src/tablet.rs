// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral ownership and lifecycle policy for tablet tools.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::input::{InputDeviceId, PenSettings};

/// Raw tablet-axis values and explicit provider change flags.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TabletAxisSample {
    pub pressure_changed: bool,
    pub pressure: f64,
    pub distance_changed: bool,
    pub distance: f64,
    pub tilt_changed: bool,
    pub tilt_x: f64,
    pub tilt_y: f64,
    pub rotation_changed: bool,
    pub rotation_degrees: f64,
    pub slider_changed: bool,
    pub slider: f64,
    pub wheel_changed: bool,
    pub wheel_delta_degrees: f64,
    pub wheel_delta_discrete: f64,
}

/// Validated axis updates ready for the compositor protocol adapter.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TabletAxisUpdate {
    pub pressure: Option<f64>,
    pub distance: Option<f64>,
    pub tilt: Option<(f64, f64)>,
    pub rotation_degrees: Option<f64>,
    pub slider: Option<f64>,
    pub wheel: Option<(f64, f64)>,
}

/// State change accepted for one physical tablet-pad control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabletPadTransition {
    ButtonPressed,
    ButtonReleased,
    AxisStarted,
    AxisUpdated,
    AxisEnded,
    ModeChanged,
    Unchanged,
}

#[derive(Debug, Default)]
struct PadState {
    mode: Option<u32>,
    pressed_buttons: HashSet<u32>,
    active_rings: HashSet<u32>,
    active_strips: HashSet<u32>,
}

/// Snapshot of controls that must receive terminal events when a pad disconnects.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TabletPadReleaseState {
    pub mode: Option<u32>,
    pub buttons: Vec<u32>,
    pub rings: Vec<u32>,
    pub strips: Vec<u32>,
}

/// Hardware-neutral state owner for physical tablet-pad controls.
#[derive(Debug, Default)]
pub struct TabletPadManager {
    pads: HashMap<InputDeviceId, PadState>,
}

impl TabletPadManager {
    /// Applies a validated pad event and suppresses duplicate state changes.
    pub fn apply(
        &mut self,
        device: InputDeviceId,
        event: aurea_desktop_api::input::InputTabletPadEvent,
    ) -> TabletPadTransition {
        use aurea_desktop_api::input::{InputButtonState, InputTabletPadEvent as Event};
        if matches!(event, Event::Key { .. }) {
            // Semantic keys have no mode-group index and must not mutate pad mode state.
            return TabletPadTransition::Unchanged;
        }
        let pad = self.pads.entry(device).or_default();
        let mode = match event {
            Event::Button { mode, .. } | Event::Ring { mode, .. } | Event::Strip { mode, .. } => {
                mode
            }
            Event::Key { .. } => unreachable!("semantic pad keys are handled above"),
        };
        if pad.mode.is_some_and(|current| current != mode) {
            // A mode switch invalidates all controls from the previous mode.
            // Report the transition once; the next sample starts the new mode.
            pad.pressed_buttons.clear();
            pad.active_rings.clear();
            pad.active_strips.clear();
            pad.mode = Some(mode);
            return TabletPadTransition::ModeChanged;
        }
        pad.mode = Some(mode);
        match event {
            Event::Button { button, state, .. } => {
                let changed = match state {
                    InputButtonState::Pressed => pad.pressed_buttons.insert(button),
                    InputButtonState::Released => pad.pressed_buttons.remove(&button),
                };
                if !changed {
                    TabletPadTransition::Unchanged
                } else if state == InputButtonState::Pressed {
                    TabletPadTransition::ButtonPressed
                } else {
                    TabletPadTransition::ButtonReleased
                }
            }
            Event::Ring {
                ring,
                position_degrees,
                ..
            } => update_axis_state(&mut pad.active_rings, ring, position_degrees),
            Event::Strip {
                strip, position, ..
            } => update_axis_state(&mut pad.active_strips, strip, position),
            Event::Key { .. } => TabletPadTransition::Unchanged,
        }
    }

    /// Extracts held controls before a pad is disconnected so protocol
    /// adapters can publish deterministic terminal events before removal.
    pub fn take_device_release_state(
        &mut self,
        device: InputDeviceId,
    ) -> Option<TabletPadReleaseState> {
        let mut pad = self.pads.remove(&device)?;
        let mut buttons = pad.pressed_buttons.drain().collect::<Vec<_>>();
        let mut rings = pad.active_rings.drain().collect::<Vec<_>>();
        let mut strips = pad.active_strips.drain().collect::<Vec<_>>();
        buttons.sort_unstable();
        rings.sort_unstable();
        strips.sort_unstable();
        Some(TabletPadReleaseState {
            mode: pad.mode,
            buttons,
            rings,
            strips,
        })
    }

    /// Clears controls from the previous mode while retaining the pad device.
    pub fn take_mode_release_state(
        &mut self,
        device: InputDeviceId,
    ) -> Option<TabletPadReleaseState> {
        let pad = self.pads.get_mut(&device)?;
        let mut buttons = pad.pressed_buttons.drain().collect::<Vec<_>>();
        let mut rings = pad.active_rings.drain().collect::<Vec<_>>();
        let mut strips = pad.active_strips.drain().collect::<Vec<_>>();
        buttons.sort_unstable();
        rings.sort_unstable();
        strips.sort_unstable();
        let mode = pad.mode.take();
        Some(TabletPadReleaseState {
            mode,
            buttons,
            rings,
            strips,
        })
    }

    pub fn current_pad_mode(&self, device: InputDeviceId) -> Option<u32> {
        self.pads.get(&device).and_then(|pad| pad.mode)
    }

    /// Releases all held controls when a pad is disconnected.
    pub fn remove_device(&mut self, device: InputDeviceId) -> bool {
        self.take_device_release_state(device).is_some()
    }

    pub fn pressed_button_count(&self, device: InputDeviceId) -> usize {
        self.pads
            .get(&device)
            .map_or(0, |pad| pad.pressed_buttons.len())
    }
}

fn update_axis_state(
    active: &mut HashSet<u32>,
    control: u32,
    position: f64,
) -> TabletPadTransition {
    if position < 0.0 {
        return if active.remove(&control) {
            TabletPadTransition::AxisEnded
        } else {
            TabletPadTransition::Unchanged
        };
    }
    if active.insert(control) {
        TabletPadTransition::AxisStarted
    } else {
        TabletPadTransition::AxisUpdated
    }
}

/// Stable identity of one physical tool reported by a tablet device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabletToolId {
    pub device: InputDeviceId,
    pub serial: u64,
    pub tool_id: u64,
}

/// Hardware identity and capabilities advertised for one native pen tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabletToolMetadata {
    pub tool_type: aurea_desktop_api::input::InputTabletToolType,
    pub hardware_serial: u64,
    pub hardware_id_wacom: u64,
    pub has_pressure: bool,
    pub has_tilt: bool,
}

/// A normalized position update for a physical tablet tool.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TabletPositionUpdate {
    pub x: Option<f64>,
    pub y: Option<f64>,
}

/// Complete hardware-neutral tablet sample before protocol adaptation.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TabletToolSample {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub axes: TabletAxisSample,
}

/// Validated position and axis values accepted by AureaOS policy.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TabletToolUpdate {
    pub position: TabletPositionUpdate,
    pub axes: TabletAxisUpdate,
}

/// State transitions accepted by the tablet policy manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabletToolTransition {
    EnteredProximity,
    LeftProximity,
    TipPressed,
    TipReleased,
    ButtonPressed,
    ButtonReleased,
    Unchanged,
    Rejected,
}

#[derive(Debug, Default)]
struct ToolState {
    in_proximity: bool,
    tip_pressed: bool,
    pressed_buttons: HashSet<u32>,
    last_position: TabletPositionUpdate,
    last_axes: TabletAxisUpdate,
    metadata: Option<TabletToolMetadata>,
}

/// Owns tablet-tool lifecycle independently of libinput and Wayland.
///
/// The compositor remains responsible for translating accepted transitions
/// to the Wayland tablet protocol. Duplicate transitions are suppressed here,
/// so protocol state and AureaOS interaction state cannot drift apart.
#[derive(Debug, Default)]
pub struct TabletInputManager {
    tools: HashMap<TabletToolId, ToolState>,
    active_sources: HashMap<(u64, u64), TabletToolId>,
}

impl TabletInputManager {
    /// Validates one native tool sample without depending on Linux input backends.
    pub fn normalize_tool_sample(
        sample: TabletToolSample,
        settings: Option<PenSettings>,
    ) -> TabletToolUpdate {
        let finite_coordinate =
            |value: Option<f64>| value.filter(|coordinate| coordinate.is_finite());
        TabletToolUpdate {
            position: TabletPositionUpdate {
                x: finite_coordinate(sample.x),
                y: finite_coordinate(sample.y),
            },
            axes: Self::normalize_axes(sample.axes, settings),
        }
    }

    /// Applies AureaOS pen-axis policy without depending on a hardware backend
    /// or Wayland protocol types. Unchanged axes remain absent.
    pub fn normalize_axes(
        sample: TabletAxisSample,
        settings: Option<PenSettings>,
    ) -> TabletAxisUpdate {
        let pressure_curve = settings.unwrap_or_default().pressure_curve();
        TabletAxisUpdate {
            pressure: sample
                .pressure_changed
                .then(|| {
                    pressure_curve
                        .apply(sample.pressure)
                        .or_else(|| sample.pressure.is_finite().then_some(sample.pressure))
                })
                .flatten(),
            distance: sample
                .distance_changed
                .then(|| {
                    sample
                        .distance
                        .is_finite()
                        .then_some(sample.distance.clamp(0.0, 1.0))
                })
                .flatten(),
            tilt: (sample.tilt_changed && sample.tilt_x.is_finite() && sample.tilt_y.is_finite())
                .then_some((
                    sample.tilt_x.clamp(-90.0, 90.0),
                    sample.tilt_y.clamp(-90.0, 90.0),
                )),
            rotation_degrees: (sample.rotation_changed && sample.rotation_degrees.is_finite())
                .then_some(sample.rotation_degrees.rem_euclid(360.0)),
            slider: (sample.slider_changed && sample.slider.is_finite())
                .then_some(sample.slider.clamp(-1.0, 1.0)),
            wheel: (sample.wheel_changed
                && sample.wheel_delta_degrees.is_finite()
                && sample.wheel_delta_discrete.is_finite())
            .then_some((sample.wheel_delta_degrees, sample.wheel_delta_discrete)),
        }
    }

    /// Validates normalized tablet-pad samples before compositor delivery.
    ///
    /// Button indices and mode are preserved verbatim. Ring/strip termination
    /// sentinels (-1) are retained; all other axis values must be finite.
    pub fn normalize_pad_event(
        event: aurea_desktop_api::input::InputTabletPadEvent,
    ) -> Option<aurea_desktop_api::input::InputTabletPadEvent> {
        use aurea_desktop_api::input::InputTabletPadEvent as PadEvent;
        match event {
            PadEvent::Button { .. } | PadEvent::Key { .. } => Some(event),
            PadEvent::Ring {
                timestamp,
                ring,
                position_degrees,
                source,
                mode,
            } => {
                if !position_degrees.is_finite() {
                    return None;
                }
                if position_degrees < 0.0 && position_degrees != -1.0 {
                    return None;
                }
                let position = if position_degrees == -1.0 {
                    -1.0
                } else {
                    position_degrees.rem_euclid(360.0)
                };
                Some(PadEvent::Ring {
                    timestamp,
                    ring,
                    position_degrees: position,
                    source,
                    mode,
                })
            }
            PadEvent::Strip {
                timestamp,
                strip,
                position,
                source,
                mode,
            } => {
                if !position.is_finite() {
                    return None;
                }
                if position < 0.0 && position != -1.0 {
                    return None;
                }
                let position = if position == -1.0 {
                    -1.0
                } else {
                    position.clamp(0.0, 1.0)
                };
                Some(PadEvent::Strip {
                    timestamp,
                    strip,
                    position,
                    source,
                    mode,
                })
            }
        }
    }

    /// Applies validated native coordinates and axes to an active tool.
    ///
    /// Partial samples update only the axes that changed; omitted values retain
    /// the last accepted state. Samples outside proximity are rejected.
    pub fn apply_native_sample(
        &mut self,
        id: TabletToolId,
        sample: TabletToolSample,
        settings: Option<PenSettings>,
    ) -> Option<TabletToolUpdate> {
        let state = self.tools.get_mut(&id)?;
        if !state.in_proximity {
            return None;
        }
        let update = Self::normalize_tool_sample(sample, settings);
        if let Some(x) = update.position.x {
            state.last_position.x = Some(x);
        }
        if let Some(y) = update.position.y {
            state.last_position.y = Some(y);
        }
        if let Some(value) = update.axes.pressure {
            state.last_axes.pressure = Some(value);
        }
        if let Some(value) = update.axes.distance {
            state.last_axes.distance = Some(value);
        }
        if let Some(value) = update.axes.tilt {
            state.last_axes.tilt = Some(value);
        }
        if let Some(value) = update.axes.rotation_degrees {
            state.last_axes.rotation_degrees = Some(value);
        }
        if let Some(value) = update.axes.slider {
            state.last_axes.slider = Some(value);
        }
        if let Some(value) = update.axes.wheel {
            state.last_axes.wheel = Some(value);
        }
        Some(update)
    }

    /// Returns the last accepted native sample state for an active tool.
    pub fn native_sample_state(&self, id: TabletToolId) -> Option<TabletToolUpdate> {
        let state = self.tools.get(&id)?;
        state.in_proximity.then_some(TabletToolUpdate {
            position: state.last_position,
            axes: state.last_axes,
        })
    }

    /// Claims the active source for a hardware-identified pen.
    ///
    /// The key uses hardware serial and Wacom hardware ID. When both are zero,
    /// the runtime tool identity remains device-local and cannot collide with
    /// another physical tablet.
    pub fn claim_active_source(&mut self, id: TabletToolId) -> Option<TabletToolId> {
        let metadata = self.native_tool_metadata(id)?;
        let key = if metadata.hardware_serial == 0 && metadata.hardware_id_wacom == 0 {
            (id.device.0, id.tool_id)
        } else {
            (metadata.hardware_serial, metadata.hardware_id_wacom)
        };
        self.active_sources
            .insert(key, id)
            .filter(|previous| *previous != id)
    }

    /// Releases an active hardware-identified pen only for its current owner.
    pub fn release_active_source(&mut self, id: TabletToolId) -> bool {
        let Some(metadata) = self.native_tool_metadata(id) else {
            return false;
        };
        let key = if metadata.hardware_serial == 0 && metadata.hardware_id_wacom == 0 {
            (id.device.0, id.tool_id)
        } else {
            (metadata.hardware_serial, metadata.hardware_id_wacom)
        };
        if self.active_sources.get(&key) != Some(&id) {
            return false;
        }
        self.active_sources.remove(&key);
        true
    }

    /// Returns whether this physical device currently owns the pen source.
    pub fn owns_active_source(&self, id: TabletToolId) -> bool {
        let Some(metadata) = self.native_tool_metadata(id) else {
            return false;
        };
        let key = if metadata.hardware_serial == 0 && metadata.hardware_id_wacom == 0 {
            (id.device.0, id.tool_id)
        } else {
            (metadata.hardware_serial, metadata.hardware_id_wacom)
        };
        self.active_sources.get(&key) == Some(&id)
    }

    /// Registers the physical tool identity before it enters proximity.
    pub fn register_native_tool(&mut self, id: TabletToolId, metadata: TabletToolMetadata) -> bool {
        let state = self.tools.entry(id).or_default();
        let changed = state.metadata != Some(metadata);
        state.metadata = Some(metadata);
        changed
    }

    /// Returns hardware identity and capabilities for a registered tool.
    pub fn native_tool_metadata(&self, id: TabletToolId) -> Option<TabletToolMetadata> {
        self.tools.get(&id)?.metadata
    }

    /// Applies a normalized lifecycle event for a physical tablet tool.
    pub fn apply_native_transition(
        &mut self,
        id: TabletToolId,
        kind: aurea_desktop_api::input::InputTabletEventKind,
        button: Option<(u32, aurea_desktop_api::input::InputButtonState)>,
    ) -> TabletToolTransition {
        use aurea_desktop_api::input::{InputButtonState, InputTabletEventKind as Kind};
        match kind {
            Kind::ProximityIn => self.proximity_in(id),
            Kind::ProximityOut => self.proximity_out(id),
            Kind::TipDown => self.set_tip(id, true),
            Kind::TipUp => self.set_tip(id, false),
            Kind::Button => match button {
                Some((code, state)) => {
                    self.set_button(id, code, state == InputButtonState::Pressed)
                }
                None => TabletToolTransition::Rejected,
            },
            Kind::Axis => {
                if self.is_in_proximity(id) {
                    TabletToolTransition::Unchanged
                } else {
                    TabletToolTransition::Rejected
                }
            }
        }
    }

    /// Records proximity entry for a physical tool.
    pub fn proximity_in(&mut self, id: TabletToolId) -> TabletToolTransition {
        let state = self.tools.entry(id).or_default();
        if state.in_proximity {
            return TabletToolTransition::Unchanged;
        }
        state.in_proximity = true;
        TabletToolTransition::EnteredProximity
    }

    /// Ends proximity and atomically clears held tip and barrel buttons.
    pub fn proximity_out(&mut self, id: TabletToolId) -> TabletToolTransition {
        let Some(state) = self.tools.get_mut(&id) else {
            return TabletToolTransition::Rejected;
        };
        if !state.in_proximity {
            return TabletToolTransition::Unchanged;
        }
        state.in_proximity = false;
        state.tip_pressed = false;
        state.pressed_buttons.clear();
        state.last_position = TabletPositionUpdate::default();
        state.last_axes = TabletAxisUpdate::default();
        TabletToolTransition::LeftProximity
    }

    /// Applies a physical tip transition only during active proximity.
    pub fn set_tip(&mut self, id: TabletToolId, pressed: bool) -> TabletToolTransition {
        let Some(state) = self.tools.get_mut(&id) else {
            return TabletToolTransition::Rejected;
        };
        if !state.in_proximity {
            return TabletToolTransition::Rejected;
        }
        if state.tip_pressed == pressed {
            return TabletToolTransition::Unchanged;
        }
        state.tip_pressed = pressed;
        if pressed {
            TabletToolTransition::TipPressed
        } else {
            TabletToolTransition::TipReleased
        }
    }

    /// Applies a physical barrel-button transition during active proximity.
    pub fn set_button(
        &mut self,
        id: TabletToolId,
        button: u32,
        pressed: bool,
    ) -> TabletToolTransition {
        let Some(state) = self.tools.get_mut(&id) else {
            return TabletToolTransition::Rejected;
        };
        if !state.in_proximity {
            return TabletToolTransition::Rejected;
        }
        let changed = if pressed {
            state.pressed_buttons.insert(button)
        } else {
            state.pressed_buttons.remove(&button)
        };
        if !changed {
            return TabletToolTransition::Unchanged;
        }
        if pressed {
            TabletToolTransition::ButtonPressed
        } else {
            TabletToolTransition::ButtonReleased
        }
    }

    /// Removes every tool belonging to a disconnected physical tablet.
    pub fn remove_device(&mut self, device: InputDeviceId) -> usize {
        let before = self.tools.len();
        let removed = self
            .tools
            .keys()
            .copied()
            .filter(|id| id.device == device)
            .collect::<Vec<_>>();
        for id in &removed {
            self.release_active_source(*id);
        }
        self.tools.retain(|id, _| id.device != device);
        before - self.tools.len()
    }

    /// Returns whether a tool is currently in proximity.
    pub fn is_in_proximity(&self, id: TabletToolId) -> bool {
        self.tools.get(&id).is_some_and(|state| state.in_proximity)
    }

    /// Returns the number of registered physical tools.
    pub fn tool_count(&self) -> usize {
        self.tools.len()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_tool_sample_validates_coordinates_and_uses_pressure_policy() {
        let update = TabletInputManager::normalize_tool_sample(
            TabletToolSample {
                x: Some(0.25),
                y: Some(f64::NAN),
                axes: TabletAxisSample {
                    pressure_changed: true,
                    pressure: 0.75,
                    tilt_changed: true,
                    tilt_x: 12.0,
                    tilt_y: -18.0,
                    ..TabletAxisSample::default()
                },
            },
            None,
        );
        assert_eq!(update.position.x, Some(0.25));
        assert_eq!(update.position.y, None);
        assert_eq!(update.axes.pressure, Some(0.75));
        assert_eq!(update.axes.tilt, Some((12.0, -18.0)));
    }

    #[test]
    fn native_tool_samples_persist_partial_axis_updates_until_proximity_ends() {
        let mut manager = TabletInputManager::default();
        let id = tool(77);
        manager.proximity_in(id);
        let first = manager.apply_native_sample(
            id,
            TabletToolSample {
                x: Some(0.2),
                y: Some(0.4),
                axes: TabletAxisSample {
                    pressure_changed: true,
                    pressure: 0.6,
                    ..TabletAxisSample::default()
                },
            },
            None,
        );
        assert!(first.is_some());
        let second = manager.apply_native_sample(
            id,
            TabletToolSample {
                x: Some(0.3),
                axes: TabletAxisSample {
                    tilt_changed: true,
                    tilt_x: 10.0,
                    tilt_y: -5.0,
                    ..TabletAxisSample::default()
                },
                ..TabletToolSample::default()
            },
            None,
        );
        assert!(second.is_some());
        let current = manager.native_sample_state(id).unwrap();
        assert_eq!(current.position.x, Some(0.3));
        assert_eq!(current.position.y, Some(0.4));
        assert_eq!(current.axes.pressure, Some(0.6));
        assert_eq!(current.axes.tilt, Some((10.0, -5.0)));
        manager.proximity_out(id);
        assert_eq!(manager.native_sample_state(id), None);
    }

    #[test]
    fn native_pen_active_source_is_exclusive_by_hardware_identity() {
        use aurea_desktop_api::input::InputTabletToolType;
        let mut manager = TabletInputManager::default();
        let first = tool(91);
        let second = TabletToolId {
            device: InputDeviceId(92),
            serial: 42,
            tool_id: 8,
        };
        let metadata = TabletToolMetadata {
            tool_type: InputTabletToolType::Pen,
            hardware_serial: 777,
            hardware_id_wacom: 888,
            has_pressure: true,
            has_tilt: true,
        };
        manager.register_native_tool(first, metadata);
        manager.register_native_tool(second, metadata);
        assert_eq!(manager.claim_active_source(first), None);
        assert_eq!(manager.claim_active_source(second), Some(first));
        assert!(!manager.owns_active_source(first));
        assert!(manager.owns_active_source(second));
        assert!(!manager.release_active_source(first));
        assert!(manager.release_active_source(second));
    }

    #[test]
    fn native_tool_metadata_is_device_scoped_and_survives_proximity() {
        use aurea_desktop_api::input::InputTabletToolType;
        let mut manager = TabletInputManager::default();
        let id = tool(88);
        let metadata = TabletToolMetadata {
            tool_type: InputTabletToolType::Eraser,
            hardware_serial: 1234,
            hardware_id_wacom: 5678,
            has_pressure: true,
            has_tilt: false,
        };
        assert!(manager.register_native_tool(id, metadata));
        assert_eq!(manager.native_tool_metadata(id), Some(metadata));
        manager.proximity_in(id);
        manager.proximity_out(id);
        assert_eq!(manager.native_tool_metadata(id), Some(metadata));
        manager.remove_device(id.device);
        assert_eq!(manager.native_tool_metadata(id), None);
    }

    #[test]
    fn axis_policy_preserves_change_flags_and_clamps_ranges() {
        let update = TabletInputManager::normalize_axes(
            TabletAxisSample {
                pressure_changed: true,
                pressure: 1.4,
                distance_changed: true,
                distance: -0.2,
                tilt_changed: true,
                tilt_x: 120.0,
                tilt_y: -120.0,
                rotation_changed: true,
                rotation_degrees: -90.0,
                slider_changed: true,
                slider: 2.0,
                wheel_changed: true,
                wheel_delta_degrees: 12.0,
                wheel_delta_discrete: 1.0,
            },
            None,
        );

        assert_eq!(update.pressure, Some(1.0));
        assert_eq!(update.distance, Some(0.0));
        assert_eq!(update.tilt, Some((90.0, -90.0)));
        assert_eq!(update.rotation_degrees, Some(270.0));
        assert_eq!(update.slider, Some(1.0));
        assert_eq!(update.wheel, Some((12.0, 1.0)));
    }

    #[test]
    fn axis_policy_omits_unchanged_and_non_finite_axes() {
        let update = TabletInputManager::normalize_axes(
            TabletAxisSample {
                pressure_changed: false,
                pressure: f64::NAN,
                distance_changed: true,
                distance: f64::INFINITY,
                tilt_changed: true,
                tilt_x: 10.0,
                tilt_y: f64::NAN,
                rotation_changed: true,
                rotation_degrees: f64::NAN,
                slider_changed: true,
                slider: f64::INFINITY,
                wheel_changed: true,
                wheel_delta_degrees: 4.0,
                wheel_delta_discrete: f64::NAN,
            },
            None,
        );

        assert_eq!(update.pressure, None);
        assert_eq!(update.distance, None);
        assert_eq!(update.tilt, None);
        assert_eq!(update.rotation_degrees, None);
        assert_eq!(update.slider, None);
        assert_eq!(update.wheel, None);
    }

    use super::*;

    fn tool(device: u64) -> TabletToolId {
        TabletToolId {
            device: InputDeviceId(device),
            serial: 42,
            tool_id: 7,
        }
    }

    #[test]
    fn tablet_pad_axis_policy_preserves_termination_and_bounds() {
        use aurea_desktop_api::input::{InputTabletPadAxisSource, InputTabletPadEvent};
        let ring = TabletInputManager::normalize_pad_event(InputTabletPadEvent::Ring {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(1),
            ring: 0,
            position_degrees: 450.0,
            source: InputTabletPadAxisSource::Finger,
            mode: 2,
        })
        .unwrap();
        assert!(
            matches!(ring, InputTabletPadEvent::Ring { position_degrees, .. } if position_degrees == 90.0)
        );

        let strip = TabletInputManager::normalize_pad_event(InputTabletPadEvent::Strip {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(2),
            strip: 1,
            position: -1.0,
            source: InputTabletPadAxisSource::Finger,
            mode: 0,
        })
        .unwrap();
        assert!(matches!(strip, InputTabletPadEvent::Strip { position, .. } if position == -1.0));
    }

    #[test]
    fn tablet_pad_policy_rejects_invalid_negative_axis_values() {
        use aurea_desktop_api::input::{InputTabletPadAxisSource, InputTabletPadEvent};
        let ring = InputTabletPadEvent::Ring {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(1),
            ring: 0,
            position_degrees: -2.0,
            source: InputTabletPadAxisSource::Finger,
            mode: 0,
        };
        let strip = InputTabletPadEvent::Strip {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(1),
            strip: 0,
            position: -0.5,
            source: InputTabletPadAxisSource::Finger,
            mode: 0,
        };
        assert!(TabletInputManager::normalize_pad_event(ring).is_none());
        assert!(TabletInputManager::normalize_pad_event(strip).is_none());
    }

    #[test]
    fn tablet_pad_mode_change_clears_previous_control_state() {
        use aurea_desktop_api::input::{
            InputButtonState, InputEventTimestampMicros, InputTabletPadEvent as Event,
        };
        let mut manager = TabletPadManager::default();
        let id = InputDeviceId(12);
        let down = Event::Button {
            timestamp: InputEventTimestampMicros(1),
            button: 1,
            state: InputButtonState::Pressed,
            mode: 0,
        };
        let switched = Event::Button {
            timestamp: InputEventTimestampMicros(2),
            button: 2,
            state: InputButtonState::Pressed,
            mode: 1,
        };
        assert_eq!(manager.apply(id, down), TabletPadTransition::ButtonPressed);
        assert_eq!(manager.pressed_button_count(id), 1);
        assert_eq!(
            manager.apply(id, switched),
            TabletPadTransition::ModeChanged
        );
        assert_eq!(manager.pressed_button_count(id), 0);
        assert_eq!(
            manager.apply(id, switched),
            TabletPadTransition::ButtonPressed
        );
    }

    #[test]
    fn tablet_pad_axis_policy_rejects_non_finite_samples() {
        use aurea_desktop_api::input::{InputTabletPadAxisSource, InputTabletPadEvent};
        let event = InputTabletPadEvent::Ring {
            timestamp: aurea_desktop_api::input::InputEventTimestampMicros(1),
            ring: 0,
            position_degrees: f64::NAN,
            source: InputTabletPadAxisSource::Finger,
            mode: 0,
        };
        assert!(TabletInputManager::normalize_pad_event(event).is_none());
    }

    #[test]
    fn tablet_pad_manager_tracks_buttons_and_axis_lifecycle() {
        use aurea_desktop_api::input::{
            InputButtonState, InputEventTimestampMicros, InputTabletPadAxisSource,
            InputTabletPadEvent as Event,
        };
        let mut manager = TabletPadManager::default();
        let id = InputDeviceId(9);
        let button = |state| Event::Button {
            timestamp: InputEventTimestampMicros(1),
            button: 2,
            state,
            mode: 0,
        };
        assert_eq!(
            manager.apply(id, button(InputButtonState::Pressed)),
            TabletPadTransition::ButtonPressed
        );
        assert_eq!(
            manager.apply(id, button(InputButtonState::Pressed)),
            TabletPadTransition::Unchanged
        );
        assert_eq!(manager.pressed_button_count(id), 1);
        let ring = |position_degrees| Event::Ring {
            timestamp: InputEventTimestampMicros(2),
            ring: 0,
            position_degrees,
            source: InputTabletPadAxisSource::Finger,
            mode: 0,
        };
        assert_eq!(
            manager.apply(id, ring(20.0)),
            TabletPadTransition::AxisStarted
        );
        assert_eq!(
            manager.apply(id, ring(30.0)),
            TabletPadTransition::AxisUpdated
        );
        assert_eq!(
            manager.apply(id, ring(-1.0)),
            TabletPadTransition::AxisEnded
        );
        assert!(manager.remove_device(id));
        assert!(!manager.remove_device(id));
    }

    fn suppresses_duplicate_proximity_and_tip_transitions() {
        let mut manager = TabletInputManager::default();
        let id = tool(1);
        assert_eq!(
            manager.proximity_in(id),
            TabletToolTransition::EnteredProximity
        );
        assert_eq!(manager.proximity_in(id), TabletToolTransition::Unchanged);
        assert_eq!(manager.set_tip(id, true), TabletToolTransition::TipPressed);
        assert_eq!(manager.set_tip(id, true), TabletToolTransition::Unchanged);
        assert_eq!(
            manager.set_tip(id, false),
            TabletToolTransition::TipReleased
        );
    }

    #[test]
    fn rejects_tip_and_button_events_outside_proximity() {
        let mut manager = TabletInputManager::default();
        let id = tool(1);
        assert_eq!(manager.set_tip(id, true), TabletToolTransition::Rejected);
        assert_eq!(
            manager.set_button(id, 0, true),
            TabletToolTransition::Rejected
        );
    }

    #[test]
    fn proximity_out_clears_held_tip_and_buttons() {
        let mut manager = TabletInputManager::default();
        let id = tool(1);
        manager.proximity_in(id);
        manager.set_tip(id, true);
        manager.set_button(id, 0, true);
        assert_eq!(
            manager.proximity_out(id),
            TabletToolTransition::LeftProximity
        );
        assert_eq!(manager.set_tip(id, false), TabletToolTransition::Rejected);
        assert_eq!(
            manager.set_button(id, 0, false),
            TabletToolTransition::Rejected
        );
        assert!(!manager.is_in_proximity(id));
    }

    #[test]
    fn disconnect_removes_only_the_selected_tablet_tools() {
        let mut manager = TabletInputManager::default();
        manager.proximity_in(tool(1));
        manager.proximity_in(tool(2));
        assert_eq!(manager.remove_device(InputDeviceId(1)), 1);
        assert_eq!(manager.tool_count(), 1);
        assert!(manager.is_in_proximity(tool(2)));
    }
}
