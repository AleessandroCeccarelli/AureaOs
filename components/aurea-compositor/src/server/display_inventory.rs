// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Runtime display inventory bridging public DisplayId values to compositor outputs.

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, Sender};

use aurea_desktop_api::display::{
    DisplayCapabilities, DisplayConnector, DisplayDescriptor, DisplayEvent, DisplayId, DisplayMode,
};

use crate::output::{OutputId, OutputRegistry};

/// Owns runtime display identifiers and their explicit mapping to compositor outputs.
///
/// DisplayId values are allocated by this registry and are never derived from
/// OutputId or physical-monitor identity evidence.
#[derive(Debug)]
pub(super) struct DisplayInventory {
    next_id: u128,
    outputs: BTreeMap<OutputId, DisplayDescriptor>,
    subscribers: Vec<Sender<DisplayEvent>>,
}

impl Default for DisplayInventory {
    fn default() -> Self {
        Self {
            next_id: 1,
            outputs: BTreeMap::new(),
            subscribers: Vec::new(),
        }
    }
}

impl DisplayInventory {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn subscribe(&mut self) -> Receiver<DisplayEvent> {
        let (sender, receiver) = mpsc::channel();
        self.subscribers.push(sender);
        receiver
    }

    pub(super) fn display_id(&self, output_id: OutputId) -> Option<DisplayId> {
        self.outputs.get(&output_id).map(|display| display.id)
    }

    pub(super) fn output_id(&self, display_id: DisplayId) -> Option<OutputId> {
        self.outputs
            .iter()
            .find_map(|(output_id, display)| (display.id == display_id).then_some(*output_id))
    }

    pub(super) fn snapshot(&self) -> Vec<DisplayDescriptor> {
        self.outputs.values().cloned().collect()
    }

    /// Reconciles descriptors against the authoritative compositor output registry.
    pub(super) fn reconcile(&mut self, registry: &OutputRegistry) -> Result<(), &'static str> {
        let current = registry
            .iter()
            .map(|output| output.id())
            .collect::<std::collections::BTreeSet<_>>();
        let removed = self
            .outputs
            .keys()
            .copied()
            .filter(|output_id| !current.contains(output_id))
            .collect::<Vec<_>>();

        for output_id in removed {
            if let Some(display) = self.outputs.remove(&output_id) {
                self.publish(DisplayEvent::Disconnected(display.id));
            }
        }

        for output in registry.iter() {
            let modes = output
                .modes()
                .iter()
                .map(|mode| {
                    DisplayMode::new(mode.width(), mode.height(), mode.refresh_millihz())
                        .ok_or("Compositor exposed an invalid display mode")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let current_mode = DisplayMode::new(
                output.current_mode().width(),
                output.current_mode().height(),
                output.current_mode().refresh_millihz(),
            )
            .ok_or("Compositor exposed an invalid current display mode")?;

            if let Some(existing) = self.outputs.get_mut(&output.id()) {
                let changed = existing.name != output.name()
                    || existing.supported_modes != modes
                    || existing.current_mode != Some(current_mode)
                    || existing.connected != true;
                existing.name = output.name().to_owned();
                existing.supported_modes = modes;
                existing.current_mode = Some(current_mode);
                existing.connected = true;
                let event = changed.then(|| existing.clone());
                if let Some(descriptor) = event {
                    self.publish(DisplayEvent::CapabilitiesChanged(descriptor));
                }
                continue;
            }

            let id = DisplayId(self.next_id);
            self.next_id = self
                .next_id
                .checked_add(1)
                .ok_or("Display runtime identifier space exhausted")?;
            let descriptor = DisplayDescriptor {
                id,
                name: output.name().to_owned(),
                connector: connector_from_name(output.name()),
                connected: true,
                supported_modes: modes,
                current_mode: Some(current_mode),
                capabilities: DisplayCapabilities::default(),
            };
            self.outputs.insert(output.id(), descriptor.clone());
            self.publish(DisplayEvent::Connected(descriptor));
        }
        Ok(())
    }

    fn publish(&mut self, event: DisplayEvent) {
        self.subscribers
            .retain(|subscriber| subscriber.send(event.clone()).is_ok());
    }
}

fn connector_from_name(name: &str) -> DisplayConnector {
    let name = name.to_ascii_lowercase();
    if name.starts_with("edp") {
        DisplayConnector::EmbeddedDisplayPort
    } else if name.starts_with("dp") {
        DisplayConnector::DisplayPort
    } else if name.starts_with("hdmi") {
        DisplayConnector::Hdmi
    } else if name.starts_with("dvi") {
        DisplayConnector::Dvi
    } else if name.starts_with("vga") {
        DisplayConnector::Vga
    } else {
        DisplayConnector::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{DisplayOutput, OutputMode};

    fn registry(id: OutputId, name: &str) -> OutputRegistry {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(id, name, vec![mode], mode, 1).unwrap();
        let mut registry = OutputRegistry::new();
        assert!(registry.register(output));
        registry
    }

    #[test]
    fn assigns_runtime_ids_without_reusing_output_ids() {
        let mut inventory = DisplayInventory::new();
        inventory.reconcile(&registry(0x1000_0002, "DP-1")).unwrap();
        let id = inventory.display_id(0x1000_0002).unwrap();
        assert_eq!(inventory.output_id(id), Some(0x1000_0002));
        assert_ne!(id.0, 0x1000_0002);
    }

    #[test]
    fn preserves_retained_ids_and_allocates_fresh_ids() {
        let mut inventory = DisplayInventory::new();
        let first = registry(10, "DP-1");
        inventory.reconcile(&first).unwrap();
        let original = inventory.display_id(10).unwrap();
        let mut next = first.clone();
        let mode = OutputMode::new(1280, 720, 60_000).unwrap();
        assert!(next.register(DisplayOutput::new(20, "HDMI-A-1", vec![mode], mode, 1).unwrap()));
        inventory.reconcile(&next).unwrap();
        assert_eq!(inventory.display_id(10), Some(original));
        assert_ne!(inventory.display_id(20), Some(original));
    }

    #[test]
    fn emits_disconnect_and_removes_mapping() {
        let mut inventory = DisplayInventory::new();
        let receiver = inventory.subscribe();
        inventory.reconcile(&registry(10, "DP-1")).unwrap();
        let id = match receiver.try_recv().unwrap() {
            DisplayEvent::Connected(display) => display.id,
            event => panic!("unexpected event: {event:?}"),
        };
        inventory.reconcile(&OutputRegistry::new()).unwrap();
        assert_eq!(inventory.output_id(id), None);
        assert!(
            matches!(receiver.try_recv(), Ok(DisplayEvent::Disconnected(found)) if found == id)
        );
    }
}
