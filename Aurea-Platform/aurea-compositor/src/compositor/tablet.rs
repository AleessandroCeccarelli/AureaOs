// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Routes libinput tablet-tool events to Smithay's Wayland tablet seat.

use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, Event, TabletToolAxisEvent, TabletToolButtonEvent,
            TabletToolEvent, TabletToolProximityEvent, TabletToolTipEvent,
        },
        libinput::LibinputInputBackend,
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Point, SERIAL_COUNTER},
    wayland::tablet_manager::{TabletDescriptor, TabletSeatTrait},
};

use super::AureaCompositor;
use crate::input::pointing::tablet_tools::AureaTabletToolDescriptor;
use crate::input::pointing::{TabletOutputTarget, id_for};

impl From<&smithay::backend::input::TabletToolDescriptor> for AureaTabletToolDescriptor {
    fn from(value: &smithay::backend::input::TabletToolDescriptor) -> Self {
        use aurea_desktop_api::input::InputTabletToolType as Tool;
        use smithay::backend::input::{TabletToolCapabilities, TabletToolType};
        let tool_type = match value.tool_type {
            TabletToolType::Pen => Tool::Pen,
            TabletToolType::Eraser => Tool::Eraser,
            TabletToolType::Brush => Tool::Brush,
            TabletToolType::Pencil => Tool::Pencil,
            TabletToolType::Airbrush => Tool::Airbrush,
            TabletToolType::Mouse => Tool::Mouse,
            TabletToolType::Lens => Tool::Lens,
            TabletToolType::Totem => Tool::Totem,
            TabletToolType::Unknown => Tool::Unknown,
        };
        Self {
            tool_type,
            hardware_serial: value.hardware_serial,
            hardware_id_wacom: value.hardware_id_wacom,
            has_pressure: value
                .capabilities
                .contains(TabletToolCapabilities::PRESSURE),
            has_tilt: value.capabilities.contains(TabletToolCapabilities::TILT),
        }
    }
}

impl AureaTabletToolDescriptor {
    /// Converts the AureaOS identity to a Smithay value for tablet-v2 seat calls.
    fn to_smithay(self) -> Option<smithay::backend::input::TabletToolDescriptor> {
        use aurea_desktop_api::input::InputTabletToolType as Tool;
        use smithay::backend::input::{TabletToolCapabilities, TabletToolType};
        let tool_type = match self.tool_type {
            Tool::Pen => TabletToolType::Pen,
            Tool::Eraser => TabletToolType::Eraser,
            Tool::Brush => TabletToolType::Brush,
            Tool::Pencil => TabletToolType::Pencil,
            Tool::Airbrush => TabletToolType::Airbrush,
            Tool::Mouse => TabletToolType::Mouse,
            Tool::Lens => TabletToolType::Lens,
            Tool::Totem => TabletToolType::Totem,
            Tool::Unknown => return None,
        };
        let mut capabilities = TabletToolCapabilities::empty();
        if self.has_pressure {
            capabilities |= TabletToolCapabilities::PRESSURE;
        }
        if self.has_tilt {
            capabilities |= TabletToolCapabilities::TILT;
        }
        Some(smithay::backend::input::TabletToolDescriptor {
            tool_type,
            hardware_serial: self.hardware_serial,
            hardware_id_wacom: self.hardware_id_wacom,
            capabilities,
        })
    }
}

/// Converts libinput microsecond timestamps to wrapping Wayland millisecond timestamps.
fn wayland_time(microseconds: u64) -> u32 {
    (microseconds / 1_000) as u32
}

/// Reserves the high-bit namespace for a pen's independent tip-contact sequence.
/// TabletToolRegistry allocates proximity IDs monotonically from the low range.
fn pen_contact_sequence(proximity_sequence: u64) -> u64 {
    proximity_sequence | (1_u64 << 63)
}

/// Gives each physical barrel button its own sequence within the pen namespace.
fn pen_button_sequence(proximity_sequence: u64, button: u32) -> u64 {
    (1_u64 << 62) | (proximity_sequence << 16) | u64::from(button & 0xffff)
}

impl AureaCompositor {
    /// Returns the effective per-device pen profile, including restored defaults.
    pub fn pen_settings(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<aurea_desktop_api::input::PenSettings> {
        self.pointer_manager.pen_settings(device)
    }

    /// Persists a validated pen profile for one connected tablet.
    ///
    /// Hardware capabilities remain authoritative: storing a preference does
    /// not advertise an axis or button that the physical tool does not expose.
    pub fn set_pen_settings(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        settings: aurea_desktop_api::input::PenSettings,
    ) -> bool {
        self.pointer_manager.set_pen_settings(device, settings)
    }

    /// Suspends active pen sessions when their explicitly assigned output vanishes.
    ///
    /// The physical tablet remains registered and keeps its preferences, but
    /// no proximity, tip or barrel-button interaction may survive without a
    /// valid coordinate space.
    pub fn suspend_tablet_output(&mut self, device: aurea_desktop_api::input::InputDeviceId) {
        let active = self.tablet_tools.active_tools_for_device(device);
        let had_active_tools = !active.is_empty();
        let tablet_seat = self.seat.tablet_seat();

        for (descriptor, time) in active {
            let Some(smithay_descriptor) = descriptor.to_smithay() else {
                continue;
            };
            let policy_id = aurea_input::TabletToolId {
                device,
                serial: descriptor.hardware_serial,
                tool_id: descriptor.hardware_id_wacom,
            };
            let _ = self
                .pointer_manager
                .tablet_input_mut()
                .proximity_out(policy_id);
            if let Some(tool) = tablet_seat.get_tool(&smithay_descriptor) {
                tool.proximity_out(time);
            }
            let sequence = self.tablet_tools.sequence_id(device, &descriptor);
            self.tablet_tools
                .set_tip_pressed(device, &descriptor, false);
            self.finish_pen_contact(device, pen_contact_sequence(sequence));
            for button in self.tablet_tools.take_pressed_buttons(device, &descriptor) {
                self.finish_pen_contact(device, pen_button_sequence(sequence, button));
            }
            self.tablet_tools.deactivate(device, &descriptor);
            self.tablet_tools.clear_location(device, &descriptor);
            self.finish_pen_proximity(device, sequence);
        }

        if had_active_tools {
            self.request_all_output_frames();
        }
    }

    /// Drops the advertised tablet when its physical libinput device disappears.
    pub fn remove_tablet_device(&mut self, device: &input::Device) {
        let device_id = id_for(device);
        self.pointer_manager
            .tablet_input_mut()
            .remove_device(device_id);
        let tablet_seat = self.seat.tablet_seat();

        // End proximity before removing the tablet/tool resources. Smithay's
        // tool handle synthesizes releases for a held pen button and tip.
        for removed in self.tablet_tools.remove_device(device_id) {
            let Some(smithay_descriptor) = removed.descriptor.to_smithay() else {
                continue;
            };
            if removed.active_time.is_some() {
                self.finish_pen_proximity(device_id, removed.sequence_id);
                self.finish_pen_contact(device_id, pen_contact_sequence(removed.sequence_id));
            }
            for button in removed.pressed_buttons {
                self.finish_pen_contact(
                    device_id,
                    pen_button_sequence(removed.sequence_id, button),
                );
            }
            if let Some(time) = removed.active_time
                && let Some(tool) = tablet_seat.get_tool(&smithay_descriptor)
            {
                tool.proximity_out(time);
            }
            if !removed.still_owned {
                tablet_seat.remove_tool(&smithay_descriptor);
            }
        }

        tablet_seat.remove_tablet(&TabletDescriptor::from(device));
        if tablet_seat.count_tablets() == 0 {
            tablet_seat.clear_tools();
            self.tablet_tools.clear();
        }
        self.request_all_output_frames();
    }

    fn tablet_area(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<(Point<i64, smithay::utils::Logical>, i32, i32)> {
        let target = self.tablet_output_target(device)?;
        let outputs = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .filter(|output| match target {
                TabletOutputTarget::All => true,
                TabletOutputTarget::Output(id) => output.id() == id,
            });

        let mut min_x = i64::MAX;
        let mut min_y = i64::MAX;
        let mut max_x = i64::MIN;
        let mut max_y = i64::MIN;
        let mut found = false;

        for output in outputs {
            let bounds = self.display.output_manager.logical_bounds(output.id()).ok()??;
            let origin = bounds.origin();
            let size = bounds.size();
            let right = origin.x.checked_add(i64::from(size.width))?;
            let bottom = origin.y.checked_add(i64::from(size.height))?;

            min_x = min_x.min(origin.x);
            min_y = min_y.min(origin.y);
            max_x = max_x.max(right);
            max_y = max_y.max(bottom);
            found = true;
        }

        if !found {
            return None;
        }

        let width = i32::try_from(max_x.checked_sub(min_x)?).ok()?;
        let height = i32::try_from(max_y.checked_sub(min_y)?).ok()?;
        if width <= 0 || height <= 0 {
            return None;
        }

        Some((Point::from((min_x, min_y)), width, height))
    }

    fn tablet_location<E>(&self, event: &E) -> Option<Point<f64, smithay::utils::Logical>>
    where
        E: AbsolutePositionEvent<LibinputInputBackend> + Event<LibinputInputBackend>,
    {
        let device_id = id_for(&event.device());
        let (origin, width, height) = self.tablet_area(device_id)?;
        let raw_x = event.x_transformed(width) / f64::from(width);
        let raw_y = event.y_transformed(height) / f64::from(height);
        let profile = self.tablet_calibration(device_id);
        let output_aspect = f64::from(width) / f64::from(height);
        let (x, y) = profile.apply(raw_x, raw_y, output_aspect)?;
        let requested = (
            origin.x as f64 + x * f64::from(width - 1),
            origin.y as f64 + y * f64::from(height - 1),
        );
        let target = self.tablet_output_target(device_id)?;
        let output_geometry = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .filter(|output| match target {
                TabletOutputTarget::All => true,
                TabletOutputTarget::Output(id) => output.id() == id,
            })
            .filter_map(|output| {
                let bounds = self
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                super::pointer_bounds::OutputGeometry::new(
                    origin.x as f64,
                    origin.y as f64,
                    f64::from(size.width),
                    f64::from(size.height),
                )
            });

        // The bounding rectangle used for tablet calibration may include gaps
        // between monitors. Keep the pen on a real enabled output instead of
        // allowing focus to land in empty desktop space.
        super::pointer_bounds::constrain_to_outputs(requested, output_geometry).map(Point::from)
    }

    fn tablet_focus(
        &self,
        location: Point<f64, smithay::utils::Logical>,
    ) -> Option<(WlSurface, Point<f64, smithay::utils::Logical>)> {
        let scene = crate::render::RenderScene::from_window_manager(&self.windowing.window_manager);
        scene.surface_under(location).map(|(surface, origin, _)| {
            (
                surface,
                Point::from((f64::from(origin.x), f64::from(origin.y))),
            )
        })
    }

    fn apply_tablet_axes<E>(
        &self,
        device_id: aurea_desktop_api::input::InputDeviceId,
        tool: &smithay::wayland::tablet_manager::TabletToolHandle,
        event: &E,
    ) where
        E: TabletToolEvent<LibinputInputBackend>,
    {
        let sample = aurea_input::TabletAxisSample {
            pressure_changed: event.pressure_has_changed(),
            pressure: event.pressure(),
            distance_changed: event.distance_has_changed(),
            distance: event.distance(),
            tilt_changed: event.tilt_has_changed(),
            tilt_x: event.tilt().0,
            tilt_y: event.tilt().1,
            rotation_changed: event.rotation_has_changed(),
            rotation_degrees: event.rotation(),
            slider_changed: event.slider_has_changed(),
            slider: event.slider_position(),
            wheel_changed: event.wheel_has_changed(),
            wheel_delta_degrees: event.wheel_delta(),
            wheel_delta_discrete: f64::from(event.wheel_delta_discrete()),
        };
        let update = aurea_input::TabletInputManager::normalize_axes(
            sample,
            self.pointer_manager.pen_settings(device_id),
        );
        if let Some(pressure) = update.pressure {
            tool.pressure(pressure);
        }
        if let Some(distance) = update.distance {
            tool.distance(distance);
        }
        if let Some(tilt) = update.tilt {
            tool.tilt(tilt);
        }
        if let Some(rotation) = update.rotation_degrees {
            tool.rotation(rotation);
        }
        if let Some(slider) = update.slider {
            tool.slider_position(slider);
        }
        if let Some((delta, discrete)) = update.wheel {
            tool.wheel(delta, discrete.round() as i32);
        }
    }

    fn ensure_tablet(
        &mut self,
        descriptor: &TabletDescriptor,
    ) -> smithay::wayland::tablet_manager::TabletHandle {
        let tablet_seat = self.seat.tablet_seat();
        if let Some(tablet) = tablet_seat.get_tablet(descriptor) {
            return tablet;
        }
        let display_handle = self.display_handle.clone();
        tablet_seat.add_tablet::<Self>(&display_handle, descriptor)
    }

    fn ensure_tablet_tool(
        &mut self,
        descriptor: &smithay::backend::input::TabletToolDescriptor,
    ) -> smithay::wayland::tablet_manager::TabletToolHandle {
        let tablet_seat = self.seat.tablet_seat();
        if let Some(tool) = tablet_seat.get_tool(descriptor) {
            return tool;
        }
        let display_handle = self.display_handle.clone();
        tablet_seat.add_tool::<Self>(self, &display_handle, descriptor)
    }

    pub fn handle_tablet_proximity<E>(&mut self, event: E)
    where
        E: TabletToolProximityEvent<LibinputInputBackend>,
    {
        let tool_descriptor = event.tool();
        let tool_identity = AureaTabletToolDescriptor::from(&tool_descriptor);
        let device_id = id_for(&event.device());
        let time = wayland_time(event.time());

        match event.state() {
            smithay::backend::input::ProximityState::In => {
                self.tablet_tools.observe(device_id, tool_identity);
                let sequence = self.tablet_tools.sequence_id(device_id, &tool_identity);
                let Some(location) = self.tablet_location(&event) else {
                    self.tablet_tools.clear_location(device_id, &tool_identity);

                    // If this is a repeated proximity-in for an already active
                    // tool, output loss must close the old native and semantic
                    // session instead of leaving a stuck proximity/contact.
                    if self.tablet_tools.is_active_on(device_id, &tool_identity) {
                        let policy_id = aurea_input::TabletToolId {
                            device: device_id,
                            serial: tool_descriptor.hardware_serial,
                            tool_id: tool_descriptor.hardware_id_wacom,
                        };
                        let _ = self
                            .pointer_manager
                            .tablet_input_mut()
                            .proximity_out(policy_id);
                        if let Some(tool) = self.seat.tablet_seat().get_tool(&tool_descriptor) {
                            tool.proximity_out(time);
                        }
                        let sequence = self.tablet_tools.sequence_id(device_id, &tool_identity);
                        self.tablet_tools
                            .set_tip_pressed(device_id, &tool_identity, false);
                        self.finish_pen_contact(device_id, pen_contact_sequence(sequence));
                        for button in self
                            .tablet_tools
                            .take_pressed_buttons(device_id, &tool_identity)
                        {
                            self.finish_pen_contact(
                                device_id,
                                pen_button_sequence(sequence, button),
                            );
                        }
                        self.tablet_tools.deactivate(device_id, &tool_identity);
                        self.finish_pen_proximity(device_id, sequence);
                        self.request_all_output_frames();
                    }
                    return;
                };
                let policy_id = aurea_input::TabletToolId {
                    device: device_id,
                    serial: tool_descriptor.hardware_serial,
                    tool_id: tool_descriptor.hardware_id_wacom,
                };
                let _ = self
                    .pointer_manager
                    .tablet_input_mut()
                    .proximity_in(policy_id);
                self.tablet_tools.update_location(
                    device_id,
                    &tool_identity,
                    (location.x, location.y),
                );
                let tablet_descriptor = TabletDescriptor::from(&event.device());
                let tablet = self.ensure_tablet(&tablet_descriptor);
                let tool = self.ensure_tablet_tool(&tool_descriptor);

                // A uniquely identified pen may move between tablets. Close
                // its previous source before activating the new physical one.
                if let Some((previous_device, previous_time)) =
                    self.tablet_tools.activate(device_id, tool_identity, time)
                {
                    if let Some(previous_tool) = self.seat.tablet_seat().get_tool(&tool_descriptor)
                    {
                        previous_tool.proximity_out(previous_time);
                    }
                    let previous_policy_id = aurea_input::TabletToolId {
                        device: previous_device,
                        serial: tool_descriptor.hardware_serial,
                        tool_id: tool_descriptor.hardware_id_wacom,
                    };
                    let _ = self
                        .pointer_manager
                        .tablet_input_mut()
                        .proximity_out(previous_policy_id);
                    let previous_sequence = self
                        .tablet_tools
                        .sequence_id(previous_device, &tool_identity);
                    self.finish_pen_contact(
                        previous_device,
                        pen_contact_sequence(previous_sequence),
                    );
                    // Switching the same uniquely identified tool between
                    // physical tablets ends the old native proximity session.
                    // Mirror its implicit tip release in the physical registry
                    // as well, otherwise a stale pressed state can reject the
                    // next real Down when that tablet becomes active again.
                    self.tablet_tools
                        .set_tip_pressed(previous_device, &tool_identity, false);
                    for button in self
                        .tablet_tools
                        .take_pressed_buttons(previous_device, &tool_identity)
                    {
                        self.finish_pen_contact(
                            previous_device,
                            pen_button_sequence(previous_sequence, button),
                        );
                    }
                    self.finish_pen_proximity(previous_device, previous_sequence);
                    tracing::debug!(
                        previous_device_id = previous_device.0,
                        device_id = device_id.0,
                        "Tablet tool changed physical source"
                    );
                }

                self.apply_tablet_axes(device_id, &tool, &event);
                self.begin_pen_proximity(device_id, sequence);
                if let Some(focus) = self.tablet_focus(location) {
                    tool.proximity_in(location, focus, &tablet, SERIAL_COUNTER.next_serial(), time);
                }
            }
            smithay::backend::input::ProximityState::Out => {
                let policy_id = aurea_input::TabletToolId {
                    device: device_id,
                    serial: tool_descriptor.hardware_serial,
                    tool_id: tool_descriptor.hardware_id_wacom,
                };
                let _ = self
                    .pointer_manager
                    .tablet_input_mut()
                    .proximity_out(policy_id);
                if !self.tablet_tools.is_active_on(device_id, &tool_identity) {
                    return;
                }
                if let Some(tool) = self.seat.tablet_seat().get_tool(&tool_descriptor) {
                    // Smithay sends native releases as part of proximity-out.
                    // Mirror that cleanup in the semantic coordinator so no
                    // pen contact or barrel-button sequence survives the exit.
                    tool.proximity_out(time);
                }
                let sequence = self.tablet_tools.sequence_id(device_id, &tool_identity);
                // Proximity-out implicitly releases a held tip at the protocol
                // layer; mirror that transition in the physical registry.
                self.tablet_tools
                    .set_tip_pressed(device_id, &tool_identity, false);
                self.finish_pen_contact(device_id, pen_contact_sequence(sequence));
                for button in self
                    .tablet_tools
                    .take_pressed_buttons(device_id, &tool_identity)
                {
                    self.finish_pen_contact(device_id, pen_button_sequence(sequence, button));
                }
                self.tablet_tools.deactivate(device_id, &tool_identity);
                self.tablet_tools.clear_location(device_id, &tool_identity);
                self.finish_pen_proximity(device_id, sequence);
            }
        }
        self.request_all_output_frames();
    }

    pub fn handle_tablet_axis<E>(&mut self, event: E)
    where
        E: TabletToolAxisEvent<LibinputInputBackend>,
    {
        let tool_descriptor = event.tool();
        let tool_identity = AureaTabletToolDescriptor::from(&tool_descriptor);
        let device_id = id_for(&event.device());
        if !self.tablet_tools.is_active_on(device_id, &tool_identity) {
            return;
        }
        let sequence = self.tablet_tools.sequence_id(device_id, &tool_identity);
        self.update_pen_proximity(device_id, sequence);
        let tablet_descriptor = TabletDescriptor::from(&event.device());
        let Some(tablet) = self.seat.tablet_seat().get_tablet(&tablet_descriptor) else {
            return;
        };
        let Some(tool) = self.seat.tablet_seat().get_tool(&tool_descriptor) else {
            return;
        };
        let time = wayland_time(event.time());

        // Pressure, distance, tilt, rotation, slider and wheel are independent
        // of desktop output mapping. Deliver valid axis samples even while
        // calibration/output geometry is temporarily unavailable.
        self.apply_tablet_axes(device_id, &tool, &event);

        let Some(location) = self.tablet_location(&event) else {
            self.tablet_tools.clear_location(device_id, &tool_identity);
            self.tablet_tools
                .update_time(device_id, &tool_identity, time);
            return;
        };
        self.tablet_tools
            .update_location(device_id, &tool_identity, (location.x, location.y));
        tool.motion(
            location,
            self.tablet_focus(location),
            &tablet,
            SERIAL_COUNTER.next_serial(),
            time,
        );
        self.tablet_tools
            .update_time(device_id, &tool_identity, time);
        self.request_all_output_frames();
    }

    pub fn handle_tablet_tip<E>(&mut self, event: E)
    where
        E: TabletToolTipEvent<LibinputInputBackend> + AbsolutePositionEvent<LibinputInputBackend>,
    {
        let descriptor = event.tool();
        let tool_identity = AureaTabletToolDescriptor::from(&descriptor);
        let device_id = id_for(&event.device());
        if !self.tablet_tools.is_active_on(device_id, &tool_identity) {
            return;
        }
        let sequence = self.tablet_tools.sequence_id(device_id, &tool_identity);
        self.update_pen_proximity(device_id, sequence);
        let Some(tool) = self.seat.tablet_seat().get_tool(&descriptor) else {
            return;
        };

        // Position/calibration can temporarily be unavailable (for example
        // while outputs are being reconfigured). That must never suppress a
        // native tablet tip transition: doing so could leave clients with a
        // permanently pressed tip.
        let location = self.tablet_location(&event);
        if let Some(location) = location {
            self.tablet_tools
                .update_location(device_id, &tool_identity, (location.x, location.y));
        } else {
            self.tablet_tools.clear_location(device_id, &tool_identity);
        }
        self.apply_tablet_axes(device_id, &tool, &event);
        let time = wayland_time(event.time());
        match event.tip_state() {
            smithay::backend::input::TabletToolTipState::Down => {
                // A duplicated physical Down must not create a second semantic
                // contact or send another native tip-down transition.
                let policy_id = aurea_input::TabletToolId {
                    device: device_id,
                    serial: descriptor.hardware_serial,
                    tool_id: descriptor.hardware_id_wacom,
                };
                if self
                    .pointer_manager
                    .tablet_input_mut()
                    .set_tip(policy_id, true)
                    != aurea_input::TabletToolTransition::TipPressed
                {
                    return;
                }
                if !self
                    .tablet_tools
                    .set_tip_pressed(device_id, &tool_identity, true)
                {
                    return;
                }
                // Freeze the semantic owner at physical tip-down. If no valid
                // mapped position exists, keep policy neutral but still deliver
                // the native Wayland tablet event.
                let owner = location
                    .map(|location| {
                        let scene =
                            crate::render::RenderScene::from_window_manager(&self.windowing.window_manager);
                        if scene.surface_under(Point::from(location)).is_some() {
                            crate::input::coordinator::InteractionOwner::Application
                        } else {
                            crate::input::coordinator::InteractionOwner::Desktop
                        }
                    })
                    .unwrap_or(crate::input::coordinator::InteractionOwner::System);
                self.begin_pen_contact(device_id, pen_contact_sequence(sequence), owner);
                tool.tip_down(SERIAL_COUNTER.next_serial(), time);
            }
            smithay::backend::input::TabletToolTipState::Up => {
                // Ignore an unmatched or duplicate Up; only a held physical
                // tip can close the native and semantic contact.
                let policy_id = aurea_input::TabletToolId {
                    device: device_id,
                    serial: descriptor.hardware_serial,
                    tool_id: descriptor.hardware_id_wacom,
                };
                if self
                    .pointer_manager
                    .tablet_input_mut()
                    .set_tip(policy_id, false)
                    != aurea_input::TabletToolTransition::TipReleased
                {
                    return;
                }
                if !self
                    .tablet_tools
                    .set_tip_pressed(device_id, &tool_identity, false)
                {
                    return;
                }
                // Always release the native contact before attempting optional
                // semantic routing; protocol state must not depend on hit-testing.
                tool.tip_up(time);
                let key = crate::input::coordinator::InteractionKey {
                    device: device_id,
                    sequence: pen_contact_sequence(sequence),
                };
                if let Ok(owner) = self
                    .interaction_coordinator
                    .finish(key, crate::input::coordinator::InputSource::Pen)
                    && owner == crate::input::coordinator::InteractionOwner::Desktop
                    && let Some(location) = location
                {
                    // A completed pen tap uses the same desktop semantic router
                    // as mouse and direct touchscreen input. Application-owned
                    // contacts remain exclusively on the native tablet protocol.
                    let settings = self
                        .pointer_manager
                        .pen_settings(device_id)
                        .unwrap_or_default();
                    let action = if tool_identity.tool_type
                        == aurea_desktop_api::input::InputTabletToolType::Eraser
                    {
                        settings.eraser_action()
                    } else {
                        settings.tip_action()
                    };
                    self.apply_desktop_pen_action(action, location);
                }
            }
        }
        self.tablet_tools
            .update_time(device_id, &tool_identity, time);
        self.request_all_output_frames();
    }

    /// Applies a configured pen action only when the desktop owns the tool.
    /// Application-owned tools continue to receive their unmodified native
    /// tablet protocol events and are never given synthetic pointer events.
    fn apply_desktop_pen_action(
        &mut self,
        action: aurea_desktop_api::input::PenButtonAction,
        location: Point<f64, smithay::utils::Logical>,
    ) {
        use aurea_desktop_api::input::PenButtonAction;
        match action {
            PenButtonAction::PrimaryClick => self.route_desktop_primary_activation(location),
            PenButtonAction::SecondaryClick => self.route_desktop_canvas_action(
                location,
                super::desktop_activation::DesktopCanvasAction::ContextMenu,
            ),
            // On the desktop canvas the rear eraser end behaves as a
            // primary pointing action (selection/activation). Application-owned
            // pens never reach this router: they retain the native Wayland
            // eraser tool type and its full drawing semantics.
            PenButtonAction::Eraser => self.route_desktop_primary_activation(location),
            // These actions require an application command/focus contract.
            // Never synthesize global keyboard shortcuts or fake middle clicks.
            PenButtonAction::MiddleClick
            | PenButtonAction::Undo
            | PenButtonAction::Redo
            | PenButtonAction::Disabled => {}
        }
    }

    pub fn handle_tablet_button<E>(&mut self, event: E)
    where
        E: TabletToolButtonEvent<LibinputInputBackend>,
    {
        let descriptor = event.tool();
        let tool_identity = AureaTabletToolDescriptor::from(&descriptor);
        let device_id = id_for(&event.device());
        if !self.tablet_tools.is_active_on(device_id, &tool_identity) {
            return;
        }
        let sequence = self.tablet_tools.sequence_id(device_id, &tool_identity);
        self.update_pen_proximity(device_id, sequence);
        let Some(tool) = self.seat.tablet_seat().get_tool(&descriptor) else {
            return;
        };
        let time = wayland_time(event.time());

        let button = event.button();
        let pressed = event.button_state() == smithay::backend::input::ButtonState::Pressed;
        // Only forward real physical transitions. Duplicate presses and
        // unmatched releases must not reach Wayland clients as extra clicks.
        let policy_id = aurea_input::TabletToolId {
            device: device_id,
            serial: descriptor.hardware_serial,
            tool_id: descriptor.hardware_id_wacom,
        };
        let expected = if pressed {
            aurea_input::TabletToolTransition::ButtonPressed
        } else {
            aurea_input::TabletToolTransition::ButtonReleased
        };
        if self
            .pointer_manager
            .tablet_input_mut()
            .set_button(policy_id, button, pressed)
            != expected
        {
            return;
        }
        if !self
            .tablet_tools
            .set_button_pressed(device_id, &tool_identity, button, pressed)
        {
            return;
        }
        let button_sequence = pen_button_sequence(sequence, button);
        match event.button_state() {
            smithay::backend::input::ButtonState::Pressed => {
                // During tip contact, the barrel button inherits the frozen
                // owner. While hovering, resolve ownership at the current pen
                // location so desktop actions work without a tip-down event.
                let tip_owner = self
                    .interaction_coordinator
                    .update(
                        crate::input::coordinator::InteractionKey {
                            device: device_id,
                            sequence: pen_contact_sequence(sequence),
                        },
                        crate::input::coordinator::InputSource::Pen,
                    )
                    .ok();
                let owner = tip_owner
                    .or_else(|| {
                        self.tablet_tools
                            .location(device_id, &tool_identity)
                            .map(|location| {
                                let scene = crate::render::RenderScene::from_window_manager(
                                    &self.windowing.window_manager,
                                );
                                if scene.surface_under(Point::from(location)).is_some() {
                                    crate::input::coordinator::InteractionOwner::Application
                                } else {
                                    crate::input::coordinator::InteractionOwner::Desktop
                                }
                            })
                    })
                    .unwrap_or(crate::input::coordinator::InteractionOwner::System);
                self.begin_pen_contact(device_id, button_sequence, owner);

                // Linux input-event-codes: BTN_STYLUS (0x14b) and
                // BTN_STYLUS2 (0x14c) are the two standard barrel buttons.
                // Keep the native tablet-tool button event below untouched.
                if owner == crate::input::coordinator::InteractionOwner::Desktop {
                    let settings = self
                        .pointer_manager
                        .pen_settings(device_id)
                        .unwrap_or_default();
                    let action = match button {
                        0x14b => Some(settings.barrel_button_1()),
                        0x14c => Some(settings.barrel_button_2()),
                        _ => None,
                    };
                    if let (Some(action), Some(location)) = (
                        action,
                        self.tablet_tools
                            .location(device_id, &tool_identity)
                            .map(|(x, y)| Point::from((x, y))),
                    ) {
                        self.apply_desktop_pen_action(action, location);
                    }
                }
            }
            smithay::backend::input::ButtonState::Released => {
                self.finish_pen_contact(device_id, button_sequence);
            }
        }
        tracing::trace!(
            device = device_id.0,
            button,
            pressed,
            "Pen barrel-button ownership updated"
        );
        tool.button(
            button,
            event.button_state(),
            SERIAL_COUNTER.next_serial(),
            time,
        );
        self.tablet_tools
            .update_time(device_id, &tool_identity, time);
        self.request_all_output_frames();
    }
}
