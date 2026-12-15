// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Runtime display inventory bridging public DisplayId values to compositor outputs.

use std::collections::BTreeMap;
use std::sync::{
    Arc, Mutex, RwLock,
    mpsc::{self, Receiver, Sender},
};

use aurea_desktop_api::display::{
    DisplayCapabilities, DisplayConfiguration, DisplayConnector, DisplayDescriptor, DisplayEvent,
    DisplayId, DisplayLayout, DisplayManagementMode, DisplayManagerSnapshot, DisplayMode,
    DisplayOutputConfiguration, DisplayPhysicalSize, DisplayPlacement, DisplayPosition,
    DisplayRefreshPolicy, DisplayScale,
};

use crate::output::{OutputId, OutputRegistry, manager::OutputManager};

/// Owns runtime display identifiers and their explicit mapping to compositor outputs.
///
/// DisplayId values are allocated by this registry and are never derived from
/// OutputId or physical-monitor identity evidence.
#[derive(Debug)]
pub(super) struct DisplayInventory {
    next_id: u128,
    outputs: BTreeMap<OutputId, DisplayDescriptor>,
    subscribers: Vec<Sender<DisplayEvent>>,
    manager_snapshot: Arc<RwLock<DisplayManagerSnapshot>>,
    manager_output_ids: Arc<RwLock<BTreeMap<DisplayId, OutputId>>>,
    manager_subscribers: Arc<Mutex<Vec<Sender<DisplayEvent>>>>,
}

impl Default for DisplayInventory {
    fn default() -> Self {
        Self {
            next_id: 1,
            outputs: BTreeMap::new(),
            subscribers: Vec::new(),
            manager_snapshot: Arc::new(RwLock::new(DisplayManagerSnapshot {
                displays: Vec::new(),
                configuration: DisplayConfiguration {
                    management_mode: DisplayManagementMode::Automatic,
                    layout: DisplayLayout::default(),
                    outputs: Vec::new(),
                },
            })),
            manager_output_ids: Arc::new(RwLock::new(BTreeMap::new())),
            manager_subscribers: Arc::new(Mutex::new(Vec::new())),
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

    pub(super) fn manager_handle(
        &self,
        configuration: super::display_configuration::DisplayConfigurationHandle,
    ) -> super::display_manager::CompositorDisplayManager {
        super::display_manager::CompositorDisplayManager::new(
            configuration,
            Arc::clone(&self.manager_snapshot),
            Arc::clone(&self.manager_output_ids),
            Arc::clone(&self.manager_subscribers),
        )
    }

    /// Reconciles the public inventory and publishes a complete API snapshot
    /// from the same authoritative logical output manager.
    pub(super) fn reconcile_manager(
        &mut self,
        manager: &OutputManager,
    ) -> Result<(), &'static str> {
        // Validate every public scale before mutating the inventory. The API
        // intentionally has a narrower range than the compositor's legacy
        // integer scale, so an unsupported value must not publish half a sync.
        for output in manager.registry().iter() {
            let numerator = output
                .fractional_scale()
                .map(|scale| scale.numerator())
                .or_else(|| output.scale().checked_mul(120))
                .ok_or("Compositor output scale overflowed the display API range")?;
            if DisplayScale::new(numerator).is_none() {
                return Err("Compositor output scale is outside the public display API range");
            }
        }

        let events = self.reconcile_inner(manager.registry())?;

        let previous = self
            .manager_snapshot
            .read()
            .map_err(|_| "Display manager snapshot lock poisoned")?
            .clone();
        let mut output_ids = BTreeMap::new();
        let mut outputs = Vec::new();
        let mut placements = Vec::new();
        let mut primary_display = None;

        for output in manager.registry().iter() {
            let Some(descriptor) = self.outputs.get(&output.id()) else {
                continue;
            };
            output_ids.insert(descriptor.id, output.id());
            let mode = DisplayMode::new(
                output.current_mode().width(),
                output.current_mode().height(),
                output.current_mode().refresh_millihz(),
            )
            .ok_or("Compositor exposed an invalid current display mode")?;
            let refresh_policy = previous
                .configuration
                .outputs
                .iter()
                .find(|entry| entry.display == descriptor.id)
                .map(|entry| entry.refresh_policy)
                .unwrap_or(DisplayRefreshPolicy::Automatic);
            outputs.push(DisplayOutputConfiguration {
                display: descriptor.id,
                mode: Some(mode),
                refresh_policy,
            });

            let position = manager.layout().get(output.id()).unwrap_or_default();
            let scale_numerator = output
                .fractional_scale()
                .map(|scale| scale.numerator())
                .or_else(|| output.scale().checked_mul(120))
                .unwrap_or(120);
            let scale = DisplayScale::new(scale_numerator)
                .ok_or("Compositor output scale is outside the public display API range")?;
            placements.push(DisplayPlacement {
                display: descriptor.id,
                enabled: output.is_enabled(),
                position: DisplayPosition::new(position.x(), position.y()),
                scale,
            });
            if output.is_enabled() && primary_display.is_none() {
                primary_display = Some(descriptor.id);
            }
        }

        // Preserve the user's primary display across hotplug and ordinary
        // inventory reconciliation. If it disappeared or became disabled,
        // fall back deterministically to the first enabled output.
        let primary_display = previous
            .configuration
            .layout
            .primary_display
            .filter(|primary| {
                placements
                    .iter()
                    .any(|placement| placement.display == *primary && placement.enabled)
            })
            .or(primary_display);

        let snapshot = DisplayManagerSnapshot {
            displays: self.snapshot(),
            configuration: DisplayConfiguration {
                management_mode: previous.configuration.management_mode,
                layout: DisplayLayout {
                    placements,
                    primary_display,
                },
                outputs,
            },
        };
        // Publish the identity map and its matching snapshot under both
        // write locks. Readers acquire these locks in the same order, so a
        // concurrent configuration request cannot observe a mixed generation.
        let mut current_output_ids = self
            .manager_output_ids
            .write()
            .map_err(|_| "Display manager mapping lock poisoned")?;
        let mut current_snapshot = self
            .manager_snapshot
            .write()
            .map_err(|_| "Display manager snapshot lock poisoned")?;
        *current_output_ids = output_ids;
        *current_snapshot = snapshot;
        drop(current_snapshot);
        drop(current_output_ids);

        // Publish lifecycle events only after the new descriptors, ID mapping,
        // and complete configuration snapshot are visible to subscribers.
        for event in events {
            self.publish(event);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn display_id(&self, output_id: OutputId) -> Option<DisplayId> {
        self.outputs.get(&output_id).map(|display| display.id)
    }

    #[cfg(test)]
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
    pub(super) fn validate_reconcile(&self, registry: &OutputRegistry) -> Result<(), &'static str> {
        // Match reconcile_manager's full public-API validation before the
        // compositor commits its logical candidate. A scale that cannot be
        // represented must fail before physical KMS state is finalized.
        for output in registry.iter() {
            let numerator = output
                .fractional_scale()
                .map(|scale| scale.numerator())
                .or_else(|| output.scale().checked_mul(120))
                .ok_or("Compositor output scale overflowed the display API range")?;
            if DisplayScale::new(numerator).is_none() {
                return Err("Compositor output scale is outside the public display API range");
            }
        }

        let mut preview = Self {
            next_id: self.next_id,
            outputs: self.outputs.clone(),
            subscribers: Vec::new(),
            manager_snapshot: Arc::new(RwLock::new(DisplayManagerSnapshot {
                displays: Vec::new(),
                configuration: DisplayConfiguration {
                    management_mode: DisplayManagementMode::Automatic,
                    layout: DisplayLayout::default(),
                    outputs: Vec::new(),
                },
            })),
            manager_output_ids: Arc::new(RwLock::new(BTreeMap::new())),
            manager_subscribers: Arc::new(Mutex::new(Vec::new())),
        };
        preview.reconcile_inner(registry).map(|_| ())
    }

    /// Reconciles descriptors against the authoritative compositor output registry.
    ///
    /// The complete registry is validated and the next inventory is prepared
    /// before changing IDs, descriptors, or subscriber-visible events. A bad
    /// mode therefore cannot leave a partially reconciled public inventory.
    #[cfg(test)]
    pub(super) fn reconcile(&mut self, registry: &OutputRegistry) -> Result<(), &'static str> {
        let events = self.reconcile_inner(registry)?;
        for event in events {
            self.publish(event);
        }
        Ok(())
    }

    fn reconcile_inner(
        &mut self,
        registry: &OutputRegistry,
    ) -> Result<Vec<DisplayEvent>, &'static str> {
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

                Ok((
                    output.id(),
                    output.name().to_owned(),
                    modes,
                    current_mode,
                    output.physical_size_mm(),
                    output.sink_hdr_advertised(),
                    output.sink_chromaticities(),
                ))
            })
            .collect::<Result<Vec<_>, &'static str>>()?;

        let current_ids = validated
            .iter()
            .map(|(output_id, _, _, _, _, _, _)| *output_id)
            .collect::<std::collections::BTreeSet<_>>();

        let mut next_outputs = BTreeMap::new();
        let mut events = Vec::new();
        let mut next_id = self.next_id;

        for (
            output_id,
            name,
            modes,
            current_mode,
            physical_size_mm,
            sink_hdr_advertised,
            sink_chromaticities,
        ) in validated
        {
            let descriptor = if let Some(existing) = self.outputs.get(&output_id) {
                let mut updated = existing.clone();
                let changed = updated.name != name
                    || updated.supported_modes != modes
                    || updated.current_mode != Some(current_mode)
                    || updated.capabilities.physical_size
                        != physical_size_mm.map(|(width_mm, height_mm)| DisplayPhysicalSize {
                            width_mm,
                            height_mm,
                        })
                    || updated.capabilities.sink_hdr_advertised != sink_hdr_advertised
                    || updated.capabilities.sink_chromaticities != sink_chromaticities
                    || !updated.connected;
                updated.name = name;
                updated.supported_modes = modes;
                updated.current_mode = Some(current_mode);
                updated.capabilities.physical_size =
                    physical_size_mm.map(|(width_mm, height_mm)| DisplayPhysicalSize {
                        width_mm,
                        height_mm,
                    });
                updated.capabilities.sink_hdr_advertised = sink_hdr_advertised;
                updated.capabilities.sink_chromaticities = sink_chromaticities;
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
                    capabilities: DisplayCapabilities {
                        physical_size: physical_size_mm.map(|(width_mm, height_mm)| {
                            DisplayPhysicalSize {
                                width_mm,
                                height_mm,
                            }
                        }),
                        sink_hdr_advertised,
                        sink_chromaticities,
                        ..DisplayCapabilities::default()
                    },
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

        Ok(events)
    }

    fn publish(&mut self, event: DisplayEvent) {
        if let Ok(mut subscribers) = self.manager_subscribers.lock() {
            subscribers.retain(|subscriber| subscriber.send(event.clone()).is_ok());
        }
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
#[path = "../../tests/unit/server/display_inventory_tests.rs"]
mod tests;
