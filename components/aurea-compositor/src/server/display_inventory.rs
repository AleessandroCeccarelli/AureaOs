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

    /// Validates a reconciliation without publishing events or changing live state.
    ///
    /// Display transactions call this before committing logical output state so
    /// an inventory validation/allocation failure cannot leave public display
    /// descriptors behind the compositor's committed configuration.
    pub(super) fn validate_reconcile(
        &self,
        registry: &OutputRegistry,
    ) -> Result<(), &'static str> {
        let mut preview = Self {
            next_id: self.next_id,
            outputs: self.outputs.clone(),
            subscribers: Vec::new(),
        };
        preview.reconcile(registry)
    }

    /// Reconciles descriptors against the authoritative compositor output registry.
    ///
    /// The complete registry is validated and the next inventory is prepared
    /// before changing IDs, descriptors, or subscriber-visible events. A bad
    /// mode therefore cannot leave a partially reconciled public inventory.
    pub(super) fn reconcile(&mut self, registry: &OutputRegistry) -> Result<(), &'static str> {
        let validated = registry
            .iter()
            .map(|output| {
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

                Ok((output.id(), output.name().to_owned(), modes, current_mode))
            })
            .collect::<Result<Vec<_>, &'static str>>()?;

        let current_ids = validated
            .iter()
            .map(|(output_id, _, _, _)| *output_id)
            .collect::<std::collections::BTreeSet<_>>();

        let mut next_outputs = BTreeMap::new();
        let mut events = Vec::new();
        let mut next_id = self.next_id;

        for (output_id, name, modes, current_mode) in validated {
            let descriptor = if let Some(existing) = self.outputs.get(&output_id) {
                let mut updated = existing.clone();
                let changed = updated.name != name
                    || updated.supported_modes != modes
                    || updated.current_mode != Some(current_mode)
                    || !updated.connected;
                updated.name = name;
                updated.supported_modes = modes;
                updated.current_mode = Some(current_mode);
                updated.connected = true;
                if changed {
                    events.push(DisplayEvent::CapabilitiesChanged(updated.clone()));
                }
                updated
            } else {
                let id = DisplayId(next_id);
                next_id = next_id
                    .checked_add(1)
                    .ok_or("Display runtime identifier space exhausted")?;
                let descriptor = DisplayDescriptor {
                    id,
                    name: name.clone(),
                    connector: connector_from_name(&name),
                    connected: true,
                    supported_modes: modes,
                    current_mode: Some(current_mode),
                    capabilities: DisplayCapabilities::default(),
                };
                events.push(DisplayEvent::Connected(descriptor.clone()));
                descriptor
            };
            next_outputs.insert(output_id, descriptor);
        }

        for (output_id, descriptor) in &self.outputs {
            if !current_ids.contains(output_id) {
                events.push(DisplayEvent::Disconnected(descriptor.id));
            }
        }

        self.outputs = next_outputs;
        self.next_id = next_id;
        for event in events {
            self.publish(event);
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
    fn failed_reconciliation_does_not_mutate_inventory_or_publish_events() {
        let mut inventory = DisplayInventory::new();
        let initial = registry(10, "DP-1");
        inventory.reconcile(&initial).unwrap();
        let original = inventory.snapshot();
        let receiver = inventory.subscribe();

        // Force identifier allocation to fail after the retained output has
        // been examined and before the newly discovered output can be added.
        inventory.next_id = u128::MAX;
        let mut changed = initial;
        let mode = OutputMode::new(1280, 720, 60_000).unwrap();
        assert!(changed.register(DisplayOutput::new(20, "HDMI-A-1", vec![mode], mode, 1).unwrap()));

        assert_eq!(
            inventory.reconcile(&changed),
            Err("Display runtime identifier space exhausted")
        );
        assert_eq!(inventory.snapshot(), original);
        assert!(receiver.try_recv().is_err());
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
