// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session wiring for network and Bluetooth platform services.

use crate::runtime::ShellRuntime;

/// Starts available platform monitors and connects their live services to the Shell.
///
/// Each service remains independently optional: failure to connect one backend
/// does not prevent the remaining desktop session from starting.
pub(super) fn attach_network_and_bluetooth(runtime: &mut ShellRuntime) {
    match aurea_system_status::NetworkManagerMonitor::start() {
        Ok(monitor) => runtime.attach_network_monitor(monitor),
        Err(error) => {
            eprintln!("AureaOS: NetworkManager status monitor unavailable: {error}");
        }
    }

    match aurea_system_status::BluetoothServiceMonitor::start() {
        Ok(monitor) => runtime.attach_bluetooth_monitor(monitor),
        Err(error) => {
            eprintln!("AureaOS: BlueZ status monitor unavailable: {error}");
        }
    }

    match aurea_system_status::BluetoothInventoryMonitor::start() {
        Ok(monitor) => runtime.attach_bluetooth_inventory_monitor(monitor),
        Err(error) => {
            eprintln!("AureaOS: Bluetooth inventory monitor unavailable: {error}");
        }
    }

    match aurea_system_status::BluetoothCommandService::start() {
        Ok(service) => runtime.attach_bluetooth_command_service(service),
        Err(error) => {
            eprintln!("AureaOS: Bluetooth controls unavailable: {error}");
        }
    }

    let (pairing_broker, pairing_agent_client) =
        aurea_system_status::PairingRequestBroker::new();
    runtime.attach_bluetooth_pairing_broker(pairing_broker);

    let permissions =
        aurea_system_status::BluetoothServicePermissionController::default();
    runtime.attach_bluetooth_service_permissions(permissions.clone());

    match aurea_system_status::BluetoothPairingAgentService::start(
        pairing_agent_client,
        permissions,
    ) {
        Ok(service) => runtime.attach_bluetooth_pairing_agent(service),
        Err(error) => {
            eprintln!("AureaOS: Bluetooth pairing agent unavailable: {error}");
        }
    }
}

/// Starts the in-process system power endpoint and attaches its live receiver.
pub(super) fn attach_power_service(runtime: &mut ShellRuntime) {
    match aurea_power_manager::transport::dbus::start_in_process() {
        Ok((handle, power_receiver)) => runtime.attach_power_service(power_receiver, handle),
        Err(error) => {
            eprintln!("AureaOS: Power1 service unavailable; power actions remain disabled: {error}")
        }
    }
}

/// Starts the session push distributor and retains its live bus session.
pub(super) fn attach_push_service(runtime: &mut ShellRuntime) {
    match crate::push_bus::PushBusSession::start() {
        Ok(session) => runtime.attach_push_service(session),
        Err(error) => {
            eprintln!("AureaOS: push distributor unavailable on the session bus: {error}");
        }
    }
}
