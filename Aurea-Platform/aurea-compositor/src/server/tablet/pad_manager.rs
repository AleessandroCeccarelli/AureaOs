// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns tablet-pad validation, mode transitions and ordered pad events.

use std::collections::{HashMap, HashSet, VecDeque};

use aurea_desktop_api::input::{InputDeviceId, InputTabletPadEvent};

use super::NativeTabletEvent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeTabletPadLifecycleEvent {
    Added {
        device: InputDeviceId,
        topology: Option<aurea_input_linux::TabletPadDescriptor>,
    },
    Removed(InputDeviceId),
}

/// Owns the state of physical tablet pads independently from pen tools.
#[derive(Debug, Default)]
pub(crate) struct NativeTabletPadManager {
    devices: HashSet<InputDeviceId>,
    topology: HashMap<InputDeviceId, aurea_input_linux::TabletPadDescriptor>,
    manager: aurea_input::TabletPadManager,
    events: VecDeque<NativeTabletEvent>,
    lifecycle_events: VecDeque<NativeTabletPadLifecycleEvent>,
    pressed_keys: HashMap<InputDeviceId, HashSet<u32>>,
    last_timestamps: HashMap<InputDeviceId, u64>,
}

impl NativeTabletPadManager {
    fn queue_control_releases(
        &mut self,
        device: InputDeviceId,
        timestamp: u64,
        state: aurea_input::TabletPadReleaseState,
    ) {
        let mode = state.mode.unwrap_or_default();
        for button in state.buttons {
            self.events.push_back(NativeTabletEvent::PadButton {
                device,
                timestamp,
                button,
                state: aurea_desktop_api::input::InputButtonState::Released,
                mode,
            });
        }
        for ring in state.rings {
            self.events.push_back(NativeTabletEvent::PadRing {
                device,
                timestamp,
                ring,
                position_degrees: -1.0,
                source: aurea_desktop_api::input::InputTabletPadAxisSource::Finger,
                mode,
            });
        }
        for strip in state.strips {
            self.events.push_back(NativeTabletEvent::PadStrip {
                device,
                timestamp,
                strip,
                position: -1.0,
                source: aurea_desktop_api::input::InputTabletPadAxisSource::Finger,
                mode,
            });
        }
    }

    pub(crate) fn add_device(
        &mut self,
        device: InputDeviceId,
        topology: Option<aurea_input_linux::TabletPadDescriptor>,
    ) -> bool {
        if self.devices.insert(device) {
            if let Some(topology) = topology {
                self.topology.insert(device, topology);
            }
            self.lifecycle_events
                .push_back(NativeTabletPadLifecycleEvent::Added {
                    device,
                    topology: self.topology.get(&device).cloned(),
                });
            true
        } else {
            false
        }
    }

    pub(crate) fn remove_device(&mut self, device: InputDeviceId) -> bool {
        let removed = self.devices.remove(&device);
        if !removed {
            return false;
        }

        // Publish terminal releases before the lifecycle removal event. This
        // prevents clients from retaining logically pressed pad controls.
        let timestamp = self.last_timestamps.remove(&device).unwrap_or_default();
        let mut keys = self
            .pressed_keys
            .remove(&device)
            .unwrap_or_default()
            .into_iter()
            .collect::<Vec<_>>();
        keys.sort_unstable();
        for key_code in keys {
            self.events.push_back(NativeTabletEvent::PadKey {
                device,
                timestamp,
                key_code,
                state: aurea_desktop_api::input::InputButtonState::Released,
            });
        }
        if let Some(state) = self.manager.take_device_release_state(device) {
            self.queue_control_releases(device, timestamp, state);
        }
        self.topology.remove(&device);
        self.lifecycle_events
            .push_back(NativeTabletPadLifecycleEvent::Removed(device));
        true
    }

    /// Returns the observed physical topology for a connected pad.
    pub(crate) fn topology(
        &self,
        device: InputDeviceId,
    ) -> Option<&aurea_input_linux::TabletPadDescriptor> {
        self.topology.get(&device)
    }

    pub(crate) fn apply_pad_event(
        &mut self,
        device: InputDeviceId,
        event: InputTabletPadEvent,
    ) -> bool {
        if !self.devices.contains(&device) {
            return false;
        }
        let Some(event) = aurea_input::TabletInputManager::normalize_pad_event(event) else {
            return false;
        };
        let timestamp = match event {
            InputTabletPadEvent::Key { timestamp, .. }
            | InputTabletPadEvent::Button { timestamp, .. }
            | InputTabletPadEvent::Ring { timestamp, .. }
            | InputTabletPadEvent::Strip { timestamp, .. } => timestamp.0,
        };
        self.last_timestamps.insert(device, timestamp);
        if let InputTabletPadEvent::Key {
            key_code, state, ..
        } = event
        {
            let pressed = self.pressed_keys.entry(device).or_default();
            let changed = match state {
                aurea_desktop_api::input::InputButtonState::Pressed => pressed.insert(key_code),
                aurea_desktop_api::input::InputButtonState::Released => pressed.remove(&key_code),
            };
            if !changed {
                return false;
            }
            self.events.push_back(NativeTabletEvent::PadKey {
                device,
                timestamp,
                key_code,
                state,
            });
            return true;
        }
        let incoming_mode = match event {
            InputTabletPadEvent::Button { mode, .. }
            | InputTabletPadEvent::Ring { mode, .. }
            | InputTabletPadEvent::Strip { mode, .. } => Some(mode),
            InputTabletPadEvent::Key { .. } => None,
        };
        if incoming_mode.is_some_and(|mode| {
            self.manager
                .current_pad_mode(device)
                .is_some_and(|current| current != mode)
        }) && let Some(releases) = self.manager.take_mode_release_state(device)
        {
            // Release every old-mode control before accepting the first sample
            // from the new mode, preserving protocol event ordering.
            self.queue_control_releases(device, timestamp, releases);
        }
        let transition = self.manager.apply(device, event);
        if matches!(transition, aurea_input::TabletPadTransition::Unchanged) {
            return false;
        }
        match event {
            InputTabletPadEvent::Key { .. } => unreachable!("semantic pad keys are queued above"),
            InputTabletPadEvent::Button {
                timestamp,
                button,
                state,
                mode,
            } => self.events.push_back(NativeTabletEvent::PadButton {
                device,
                timestamp: timestamp.0,
                button,
                state,
                mode,
            }),
            InputTabletPadEvent::Ring {
                timestamp,
                ring,
                position_degrees,
                source,
                mode,
            } => self.events.push_back(NativeTabletEvent::PadRing {
                device,
                timestamp: timestamp.0,
                ring,
                position_degrees,
                source,
                mode,
            }),
            InputTabletPadEvent::Strip {
                timestamp,
                strip,
                position,
                source,
                mode,
            } => self.events.push_back(NativeTabletEvent::PadStrip {
                device,
                timestamp: timestamp.0,
                strip,
                position,
                source,
                mode,
            }),
        }
        true
    }

    pub(crate) fn drain_lifecycle_events(
        &mut self,
    ) -> impl Iterator<Item = NativeTabletPadLifecycleEvent> + '_ {
        self.lifecycle_events.drain(..)
    }

    pub(crate) fn drain_events(&mut self) -> impl Iterator<Item = NativeTabletEvent> + '_ {
        self.events.drain(..)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_desktop_api::input::{
        InputButtonState, InputEventTimestampMicros, InputTabletPadAxisSource,
    };

    #[test]
    fn pad_manager_validates_axis_events_and_preserves_values() {
        let device = InputDeviceId(9);
        let mut manager = NativeTabletPadManager::default();
        manager.add_device(device, None);
        assert!(manager.apply_pad_event(
            device,
            InputTabletPadEvent::Ring {
                timestamp: InputEventTimestampMicros(10),
                ring: 0,
                position_degrees: 90.0,
                source: InputTabletPadAxisSource::Finger,
                mode: 0,
            }
        ));
        assert!(!manager.apply_pad_event(
            device,
            InputTabletPadEvent::Strip {
                timestamp: InputEventTimestampMicros(11),
                strip: 0,
                position: f64::NAN,
                source: InputTabletPadAxisSource::Finger,
                mode: 0,
            }
        ));
        assert!(matches!(
            manager.drain_events().next(),
            Some(NativeTabletEvent::PadRing {
                position_degrees: 90.0,
                ..
            })
        ));
    }

    #[test]
    fn pad_manager_preserves_semantic_keys_without_mode_state() {
        let device = InputDeviceId(19);
        let mut manager = NativeTabletPadManager::default();
        manager.add_device(device, None);
        assert!(manager.apply_pad_event(
            device,
            InputTabletPadEvent::Key {
                timestamp: InputEventTimestampMicros(42),
                key_code: 0x1008,
                state: InputButtonState::Pressed,
            }
        ));
        assert!(matches!(
            manager.drain_events().next(),
            Some(NativeTabletEvent::PadKey {
                timestamp: 42,
                key_code: 0x1008,
                state: InputButtonState::Pressed,
                ..
            })
        ));
    }

    #[test]
    fn pad_manager_removes_device_state() {
        let device = InputDeviceId(20);
        let mut manager = NativeTabletPadManager::default();
        manager.add_device(device, None);
        assert!(manager.remove_device(device));
        assert!(!manager.remove_device(device));
        assert!(!manager.apply_pad_event(
            device,
            InputTabletPadEvent::Key {
                timestamp: InputEventTimestampMicros(1),
                key_code: 10,
                state: InputButtonState::Released,
            }
        ));
    }

    #[test]
    fn disconnect_emits_releases_for_every_held_pad_control_before_removal() {
        let device = InputDeviceId(21);
        let mut manager = NativeTabletPadManager::default();
        manager.add_device(device, None);

        for event in [
            InputTabletPadEvent::Key {
                timestamp: InputEventTimestampMicros(100),
                key_code: 0x1008,
                state: InputButtonState::Pressed,
            },
            InputTabletPadEvent::Button {
                timestamp: InputEventTimestampMicros(101),
                button: 3,
                state: InputButtonState::Pressed,
                mode: 2,
            },
            InputTabletPadEvent::Ring {
                timestamp: InputEventTimestampMicros(102),
                ring: 1,
                position_degrees: 90.0,
                source: InputTabletPadAxisSource::Finger,
                mode: 2,
            },
            InputTabletPadEvent::Strip {
                timestamp: InputEventTimestampMicros(103),
                strip: 4,
                position: 0.5,
                source: InputTabletPadAxisSource::Finger,
                mode: 2,
            },
        ] {
            assert!(manager.apply_pad_event(device, event));
        }
        let _ = manager.drain_events().count();

        assert!(manager.remove_device(device));
        let releases = manager.drain_events().collect::<Vec<_>>();
        assert_eq!(releases.len(), 4);
        assert!(matches!(&releases[0], NativeTabletEvent::PadKey {
            device: event_device, timestamp: 103, key_code: 0x1008,
            state: InputButtonState::Released,
        } if *event_device == device));
        assert!(matches!(&releases[1], NativeTabletEvent::PadButton {
            device: event_device, timestamp: 103, button: 3, mode: 2,
            state: InputButtonState::Released,
        } if *event_device == device));
        assert!(matches!(&releases[2], NativeTabletEvent::PadRing {
            device: event_device, timestamp: 103, ring: 1, position_degrees: -1.0,
            mode: 2, ..
        } if *event_device == device));
        assert!(matches!(&releases[3], NativeTabletEvent::PadStrip {
            device: event_device, timestamp: 103, strip: 4, position: -1.0,
            mode: 2, ..
        } if *event_device == device));
        assert!(!manager.apply_pad_event(
            device,
            InputTabletPadEvent::Key {
                timestamp: InputEventTimestampMicros(104),
                key_code: 0x1008,
                state: InputButtonState::Released,
            }
        ));
    }

    #[test]
    fn duplicate_pad_key_transitions_are_suppressed() {
        let device = InputDeviceId(22);
        let mut manager = NativeTabletPadManager::default();
        manager.add_device(device, None);
        let pressed = InputTabletPadEvent::Key {
            timestamp: InputEventTimestampMicros(1),
            key_code: 0x1008,
            state: InputButtonState::Pressed,
        };
        assert!(manager.apply_pad_event(device, pressed));
        assert!(!manager.apply_pad_event(device, pressed));
        assert_eq!(manager.drain_events().count(), 1);
    }

    #[test]
    fn mode_change_releases_old_controls_before_accepting_new_mode_input() {
        let device = InputDeviceId(23);
        let mut manager = NativeTabletPadManager::default();
        manager.add_device(device, None);
        assert!(manager.apply_pad_event(
            device,
            InputTabletPadEvent::Button {
                timestamp: InputEventTimestampMicros(10),
                button: 1,
                state: InputButtonState::Pressed,
                mode: 0,
            }
        ));
        let _ = manager.drain_events().count();

        assert!(manager.apply_pad_event(
            device,
            InputTabletPadEvent::Button {
                timestamp: InputEventTimestampMicros(11),
                button: 2,
                state: InputButtonState::Pressed,
                mode: 1,
            }
        ));
        let events = manager.drain_events().collect::<Vec<_>>();
        assert_eq!(events.len(), 2);
        assert!(matches!(
            &events[0],
            NativeTabletEvent::PadButton {
                button: 1,
                state: InputButtonState::Released,
                mode: 0,
                ..
            }
        ));
        assert!(matches!(
            &events[1],
            NativeTabletEvent::PadButton {
                button: 2,
                state: InputButtonState::Pressed,
                mode: 1,
                ..
            }
        ));
    }
}
