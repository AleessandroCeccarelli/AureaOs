// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Ordered native-event ingress with per-connection lineage.

use aurea_desktop_api::input::{
    BackendInstanceId, DeviceRuntimeKey, InputDeviceId, InputEvent,
    InputEventEnvelope,
};
use input::event::{Event as LibinputEvent, EventTrait};

use crate::{
    DeviceGenerationTracker, LinuxInputDeviceEvent, id_for,
    normalize_device_event, normalize_event,
};

/// Messages emitted by the Linux ingress boundary.
#[derive(Debug)]
pub enum LinuxInputMessage {
    DeviceAdded {
        device: input::Device,
        id: InputDeviceId,
    },
    DeviceRemoved {
        device: input::Device,
        id: InputDeviceId,
    },
    Input(InputEvent),
}

/// Assigns device generations and event sequences before events leave the
/// native Linux backend. One router belongs to exactly one backend instance.
#[derive(Debug)]
pub struct LinuxInputIngress {
    backend: BackendInstanceId,
    generations: DeviceGenerationTracker,
}

impl LinuxInputIngress {
    pub fn new(backend: BackendInstanceId) -> Self {
        Self {
            backend,
            generations: DeviceGenerationTracker::default(),
        }
    }

    /// Converts one libinput event into an ordered, lineage-bearing message.
    ///
    /// Device-added events activate a generation before their envelope is
    /// emitted. Device-removed events are enveloped before that generation is
    /// retired, so all preceding samples remain ordered and later stale samples
    /// are rejected.
    pub fn ingest(
        &mut self,
        event: input::Event,
    ) -> Option<InputEventEnvelope<LinuxInputMessage>> {
        let source_device = event.device();
        let lifecycle = normalize_device_event(event);
        match lifecycle {
            Some(LinuxInputDeviceEvent::Added(device)) => {
                let id = id_for(&device);
                let key = DeviceRuntimeKey::new(self.backend, id.0);
                let instance = self.generations.connect(key);
                self.generations.envelope(
                    instance,
                    None,
                    LinuxInputMessage::DeviceAdded { device, id },
                )
            }
            Some(LinuxInputDeviceEvent::Removed(device)) => {
                let id = id_for(&device);
                let key = DeviceRuntimeKey::new(self.backend, id.0);
                let instance = self.generations.current(key)?;
                let envelope = self.generations.envelope(
                    instance,
                    None,
                    LinuxInputMessage::DeviceRemoved { device, id },
                );
                self.generations.disconnect(key);
                envelope
            }
            None => {
                // Capture the source handle before normalization consumes the
                // native event. Events without an active connection are stale.
                let id = id_for(&source_device);
                let key = DeviceRuntimeKey::new(self.backend, id.0);
                let instance = self.generations.current(key)?;
                let payload = normalize_event(event)?;
                self.generations
                    .envelope(instance, None, LinuxInputMessage::Input(payload))
            }
        }
    }

    pub fn active_devices(&self) -> usize {
        self.generations.active_count()
    }
}
