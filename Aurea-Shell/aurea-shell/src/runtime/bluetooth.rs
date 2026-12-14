// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! BlueZ service lifecycle and projection into the Shell's semantic status model.

use super::ShellRuntime;
use aurea_system_status::{
    BluetoothCommand, BluetoothCommandResult, BluetoothCommandService, BluetoothInventoryMonitor,
    BluetoothServiceMonitor, BluetoothServiceStatus, PairingDecision, PairingPrompt,
    PairingRequestBroker,
};

impl ShellRuntime {
    /// Attaches the shared service-permission policy used by Settings and BlueZ Agent1.
    pub fn attach_bluetooth_service_permissions(
        &mut self,
        permissions: aurea_system_status::BluetoothServicePermissionController,
    ) {
        self.bluetooth_service_permissions = Some(permissions);
    }

    /// Changes the session rule for one service exposed by a currently known peer.
    pub fn set_bluetooth_service_permission(
        &self,
        device_id: &str,
        service_uuid: &str,
        permission: aurea_system_status::BluetoothServicePermission,
    ) -> Result<(), String> {
        self.require_bluetooth_device(device_id)?;
        let device = self
            .desktop
            .bluetooth
            .devices()
            .iter()
            .find(|device| device.id == device_id)
            .ok_or_else(|| "Bluetooth device is no longer available".to_owned())?;
        if !device.paired {
            return Err("Service permissions are available only for paired devices".to_owned());
        }
        if !device
            .service_uuids
            .iter()
            .any(|uuid| uuid.eq_ignore_ascii_case(service_uuid))
        {
            return Err("The requested service is not exposed by this device".to_owned());
        }
        let permissions = self
            .bluetooth_service_permissions
            .as_ref()
            .ok_or_else(|| "Bluetooth service permissions are unavailable".to_owned())?;
        permissions.set_permission(device_id, service_uuid, permission);
        Ok(())
    }

    /// Attaches the Settings-facing endpoint for BlueZ Agent1 prompts.
    pub fn attach_bluetooth_pairing_broker(&mut self, broker: PairingRequestBroker) {
        self.bluetooth_pairing_broker = Some(broker);
    }

    /// Retains the registered BlueZ Agent1 worker for the session lifetime.
    pub fn attach_bluetooth_pairing_agent(
        &mut self,
        service: aurea_system_status::BluetoothPairingAgentService,
    ) {
        self.bluetooth_pairing_agent = Some(service);
    }

    /// Moves Agent1 prompts into the presentation-independent Settings model.
    /// Sensitive PIN/passkey input is never retained in this model.
    pub fn poll_bluetooth_pairing_prompts(&mut self) {
        let prompts = self.take_bluetooth_pairing_prompts();
        for prompt in prompts {
            // A prompt may have been queued just before its peer disappeared
            // from BlueZ. Never surface an action for an object path that is
            // no longer part of the current inventory.
            if !self
                .desktop
                .bluetooth
                .devices()
                .iter()
                .any(|device| device.id == prompt.device_path)
            {
                if let Some(broker) = self.bluetooth_pairing_broker.as_ref() {
                    broker.cancel_device(&prompt.device_path);
                }
                continue;
            }

            // The desktop prompt list is deliberately bounded. When it
            // reaches capacity, cancel the oldest Agent1 request as well as
            // evicting its visual entry; otherwise BlueZ could wait for a
            // decision that can no longer be delivered by Settings.
            if self.desktop.bluetooth.pending_pairing_prompts().len()
                >= crate::desktop::BluetoothInventoryState::MAX_PENDING_PAIRING_PROMPTS
            {
                if let Some(oldest) = self.desktop.bluetooth.pending_pairing_prompts().first() {
                    let request_id = oldest.request_id;
                    if let Some(broker) = self.bluetooth_pairing_broker.as_ref() {
                        broker.cancel(request_id);
                    }
                    self.desktop.bluetooth.remove_pairing_prompt(request_id);
                }
            }

            let kind = match &prompt.kind {
                aurea_system_status::PairingPromptKind::RequestPinCode => {
                    crate::desktop::BluetoothPairingPromptKind::RequestPinCode
                }
                aurea_system_status::PairingPromptKind::RequestPasskey => {
                    crate::desktop::BluetoothPairingPromptKind::RequestPasskey
                }
                aurea_system_status::PairingPromptKind::ConfirmPasskey { passkey } => {
                    crate::desktop::BluetoothPairingPromptKind::ConfirmPasskey { passkey: *passkey }
                }
                aurea_system_status::PairingPromptKind::AuthorizePairing => {
                    crate::desktop::BluetoothPairingPromptKind::AuthorizePairing
                }
                aurea_system_status::PairingPromptKind::AuthorizeService { uuid } => {
                    crate::desktop::BluetoothPairingPromptKind::AuthorizeService {
                        uuid: uuid.clone(),
                    }
                }
                aurea_system_status::PairingPromptKind::DisplayPasskey { passkey, entered } => {
                    crate::desktop::BluetoothPairingPromptKind::DisplayPasskey {
                        passkey: *passkey,
                        entered: *entered,
                    }
                }
                aurea_system_status::PairingPromptKind::DisplayPinCode { pin_code } => {
                    crate::desktop::BluetoothPairingPromptKind::DisplayPinCode {
                        pin_code: pin_code.clone(),
                    }
                }
            };
            self.desktop.bluetooth.upsert_pairing_prompt(
                crate::desktop::BluetoothPairingPromptState {
                    request_id: prompt.request_id,
                    device_id: prompt.device_path,
                    kind,
                },
            );
        }

        // BlueZ may cancel or release Agent1 without a corresponding inventory
        // change. Reconcile interactive UI prompts against the broker so stale
        // credential dialogs disappear immediately after timeout or cancellation.
        if let Some(broker) = self.bluetooth_pairing_broker.as_ref() {
            let stale_requests: Vec<u64> = self
                .desktop
                .bluetooth
                .pending_pairing_prompts()
                .iter()
                .filter(|prompt| {
                    matches!(
                        &prompt.kind,
                        crate::desktop::BluetoothPairingPromptKind::RequestPinCode
                            | crate::desktop::BluetoothPairingPromptKind::RequestPasskey
                            | crate::desktop::BluetoothPairingPromptKind::ConfirmPasskey { .. }
                            | crate::desktop::BluetoothPairingPromptKind::AuthorizePairing
                            | crate::desktop::BluetoothPairingPromptKind::AuthorizeService { .. }
                    )
                })
                .filter(|prompt| !broker.is_pending(prompt.request_id))
                .map(|prompt| prompt.request_id)
                .collect();
            for request_id in stale_requests {
                self.desktop.bluetooth.remove_pairing_prompt(request_id);
            }
        }
    }

    /// Delivers one-shot secrets from the compositor-owned input surface
    /// directly to the matching BlueZ Agent1 request.
    pub fn poll_bluetooth_secret_input(
        &mut self,
        controller: &aurea_desktop_api::credential_interaction::SecretInputController,
    ) {
        use aurea_desktop_api::credential_interaction::{SecretInputKind, SecretRequestResponse};
        controller.expire();
        let Some((request_id, response)) = controller.take_response() else {
            return;
        };
        let Some(request_id) = request_id
            .as_str()
            .strip_prefix("bluetooth:")
            .and_then(|value| value.parse::<u64>().ok())
        else {
            return;
        };

        let decision = match response {
            SecretRequestResponse::Submitted(secret) => match secret.kind() {
                SecretInputKind::BluetoothPin => PairingDecision::ProvidePinCode(secret),
                SecretInputKind::NumericCode { digits: 6 } => {
                    PairingDecision::ProvidePasskey(secret)
                }
                _ => PairingDecision::Reject,
            },
            SecretRequestResponse::Cancelled | SecretRequestResponse::TimedOut => {
                PairingDecision::Cancel
            }
        };
        if let Err(error) = self.respond_to_bluetooth_pairing(request_id, decision) {
            eprintln!("AureaOS: Bluetooth credential response could not be delivered: {error}");
        }
    }

    /// Drains pending pairing prompts without blocking the Shell event loop.
    fn take_bluetooth_pairing_prompts(&self) -> Vec<PairingPrompt> {
        let Some(broker) = self.bluetooth_pairing_broker.as_ref() else {
            return Vec::new();
        };
        let mut prompts = Vec::new();
        while let Ok(prompt) = broker.try_recv() {
            prompts.push(prompt);
        }
        prompts
    }

    /// Returns the user's explicit decision to the waiting BlueZ Agent1 call.
    pub fn respond_to_bluetooth_pairing(
        &mut self,
        request_id: u64,
        decision: PairingDecision,
    ) -> Result<(), String> {
        let broker = self
            .bluetooth_pairing_broker
            .as_ref()
            .ok_or_else(|| "Bluetooth pairing is unavailable".to_owned())?;
        broker.respond(request_id, decision).map_err(|error| {
            format!("Bluetooth pairing request could not be completed: {error:?}")
        })?;
        self.desktop.bluetooth.remove_pairing_prompt(request_id);
        Ok(())
    }

    /// Cancels pending prompts for a peer when BlueZ cancels or releases it.
    pub fn cancel_bluetooth_pairing_for_device(&mut self, device_id: &str) -> usize {
        let cancelled = self
            .bluetooth_pairing_broker
            .as_ref()
            .map(|broker| broker.cancel_device(device_id))
            .unwrap_or(0);
        let request_ids: Vec<u64> = self
            .desktop
            .bluetooth
            .pending_pairing_prompts()
            .iter()
            .filter(|prompt| prompt.device_id == device_id)
            .map(|prompt| prompt.request_id)
            .collect();
        for request_id in request_ids {
            self.desktop.bluetooth.remove_pairing_prompt(request_id);
        }
        cancelled
    }

    /// Attaches the asynchronous BlueZ command worker.
    pub fn attach_bluetooth_command_service(&mut self, service: BluetoothCommandService) {
        self.bluetooth_commands = Some(service);
    }

    /// Queues a Bluetooth operation without blocking the Shell event loop.
    pub fn submit_bluetooth_command(&self, command: BluetoothCommand) -> Result<u64, String> {
        let service = self
            .bluetooth_commands
            .as_ref()
            .ok_or_else(|| "Bluetooth controls are unavailable".to_owned())?;
        service.submit(command).map_err(|error| match error {
            std::sync::mpsc::TrySendError::Full(_) => "Bluetooth service is busy".to_owned(),
            std::sync::mpsc::TrySendError::Disconnected(_) => {
                "Bluetooth service is unavailable".to_owned()
            }
        })
    }

    /// Powers a known adapter on or off. Paths not present in the current
    /// BlueZ inventory are rejected before reaching the system service.
    pub fn set_bluetooth_adapter_powered(
        &self,
        adapter_id: &str,
        powered: bool,
    ) -> Result<u64, String> {
        self.require_bluetooth_adapter(adapter_id)?;
        self.submit_bluetooth_command(BluetoothCommand::SetPowered {
            adapter_path: adapter_id.to_owned(),
            powered,
        })
    }

    /// Controls whether the adapter is visible to nearby Bluetooth devices.
    pub fn set_bluetooth_adapter_discoverable(
        &self,
        adapter_id: &str,
        discoverable: bool,
    ) -> Result<u64, String> {
        self.require_bluetooth_adapter(adapter_id)?;
        self.submit_bluetooth_command(BluetoothCommand::SetDiscoverable {
            adapter_path: adapter_id.to_owned(),
            discoverable,
        })
    }

    /// Starts discovery on a known adapter.
    pub fn start_bluetooth_discovery(&self, adapter_id: &str) -> Result<u64, String> {
        self.require_bluetooth_adapter(adapter_id)?;
        self.submit_bluetooth_command(BluetoothCommand::StartDiscovery {
            adapter_path: adapter_id.to_owned(),
        })
    }

    /// Stops discovery on a known adapter.
    pub fn stop_bluetooth_discovery(&self, adapter_id: &str) -> Result<u64, String> {
        self.require_bluetooth_adapter(adapter_id)?;
        self.submit_bluetooth_command(BluetoothCommand::StopDiscovery {
            adapter_path: adapter_id.to_owned(),
        })
    }

    /// Starts secure pairing for a known peer. BlueZ Agent1 mediates all
    /// PIN, passkey and confirmation prompts; trust is not granted implicitly.
    pub fn pair_bluetooth_device(&self, device_id: &str) -> Result<u64, String> {
        self.require_bluetooth_device(device_id)?;
        self.submit_bluetooth_command(BluetoothCommand::PairDevice {
            device_path: device_id.to_owned(),
        })
    }

    /// Changes trust explicitly; pairing never grants trust automatically.
    pub fn set_bluetooth_device_trusted(
        &self,
        device_id: &str,
        trusted: bool,
    ) -> Result<u64, String> {
        self.require_bluetooth_device(device_id)?;
        let device = self
            .desktop
            .bluetooth
            .devices()
            .iter()
            .find(|device| device.id == device_id)
            .ok_or_else(|| "Bluetooth device is no longer available".to_owned())?;
        if !device.paired {
            return Err("A device must be paired before it can be trusted".to_owned());
        }
        self.submit_bluetooth_command(BluetoothCommand::SetDeviceTrusted {
            device_path: device_id.to_owned(),
            trusted,
        })
    }

    /// Connects a device already present in the current inventory.
    pub fn connect_bluetooth_device(&self, device_id: &str) -> Result<u64, String> {
        self.require_bluetooth_device(device_id)?;
        self.submit_bluetooth_command(BluetoothCommand::ConnectDevice {
            device_path: device_id.to_owned(),
        })
    }

    /// Disconnects a device already present in the current inventory.
    pub fn disconnect_bluetooth_device(&self, device_id: &str) -> Result<u64, String> {
        self.require_bluetooth_device(device_id)?;
        self.submit_bluetooth_command(BluetoothCommand::DisconnectDevice {
            device_path: device_id.to_owned(),
        })
    }

    /// Removes a known device and its pairing from a known adapter.
    pub fn remove_bluetooth_device(
        &self,
        adapter_id: &str,
        device_id: &str,
    ) -> Result<u64, String> {
        self.require_bluetooth_adapter(adapter_id)?;
        self.require_bluetooth_device(device_id)?;
        self.submit_bluetooth_command(BluetoothCommand::RemoveDevice {
            adapter_path: adapter_id.to_owned(),
            device_path: device_id.to_owned(),
        })
    }

    fn require_bluetooth_adapter(&self, adapter_id: &str) -> Result<(), String> {
        if self
            .desktop
            .bluetooth
            .adapters()
            .iter()
            .any(|adapter| adapter.id == adapter_id)
        {
            Ok(())
        } else {
            Err("Bluetooth adapter is no longer available".to_owned())
        }
    }

    fn require_bluetooth_device(&self, device_id: &str) -> Result<(), String> {
        if self
            .desktop
            .bluetooth
            .devices()
            .iter()
            .any(|device| device.id == device_id)
        {
            Ok(())
        } else {
            Err("Bluetooth device is no longer available".to_owned())
        }
    }

    /// Returns completed Bluetooth operations accumulated by the runtime.
    pub fn take_bluetooth_command_results(&mut self) -> Vec<BluetoothCommandResult> {
        self.completed_bluetooth_commands.drain(..).collect()
    }

    /// Collects worker completions without blocking the Shell event loop.
    pub fn poll_bluetooth_command_results(&mut self) {
        let Some(service) = self.bluetooth_commands.as_ref() else {
            return;
        };
        while let Ok(result) = service.try_recv() {
            if self.completed_bluetooth_commands.len() == 32 {
                self.completed_bluetooth_commands.pop_front();
            }
            self.completed_bluetooth_commands.push_back(result);
        }
    }

    /// Attaches the read-only BlueZ availability provider to the session.
    pub fn attach_bluetooth_monitor(&mut self, monitor: BluetoothServiceMonitor) {
        self.bluetooth_monitor = Some(monitor);
    }

    /// Attaches the read-only BlueZ adapter/device inventory provider.
    pub fn attach_bluetooth_inventory_monitor(&mut self, monitor: BluetoothInventoryMonitor) {
        self.bluetooth_inventory_monitor = Some(monitor);
    }

    /// Applies BlueZ service availability without inventing adapter power or pairing state.
    pub fn poll_bluetooth_status(&mut self) {
        let Some(monitor) = self.bluetooth_monitor.as_ref() else {
            return;
        };
        let mut latest = None;
        while let Ok(status) = monitor.try_recv() {
            latest = Some(status);
        }
        let Some(status) = latest else {
            return;
        };

        if status == BluetoothServiceStatus::Unavailable {
            if let Some(broker) = self.bluetooth_pairing_broker.as_ref() {
                broker.cancel_all_pending();
            }
            self.desktop.bluetooth.mark_unavailable();
            self.desktop
                .system_status
                .set_bluetooth(crate::desktop::BluetoothStatus {
                    available: false,
                    enabled: false,
                    connected_devices: 0,
                });
        } else {
            let mut bluetooth = self.desktop.system_status.bluetooth();
            bluetooth.available = true;
            self.desktop.system_status.set_bluetooth(bluetooth);
        }
        self.publish_dock_system_status();
    }

    /// Projects the latest complete BlueZ inventory into Shell-owned models.
    pub fn poll_bluetooth_inventory(&mut self) {
        let Some(monitor) = self.bluetooth_inventory_monitor.as_ref() else {
            return;
        };
        let mut latest = None;
        while let Ok(inventory) = monitor.try_recv() {
            latest = Some(inventory);
        }
        let Some(inventory) = latest else {
            return;
        };

        let adapters = inventory
            .adapters
            .into_iter()
            .map(|adapter| crate::desktop::BluetoothAdapterState {
                id: adapter.object_path,
                name: adapter.name,
                powered: adapter.powered,
                discoverable: adapter.discoverable,
                discovering: adapter.discovering,
            })
            .collect();
        let devices = inventory
            .devices
            .into_iter()
            .map(|device| crate::desktop::BluetoothDeviceState {
                id: device.object_path,
                name: device.name,
                paired: device.paired,
                connected: device.connected,
                trusted: device.trusted,
                battery_percentage: device.battery_percentage,
                service_uuids: device.service_uuids,
            })
            .collect();

        // Keep the Agent1 broker and the visible Settings model in sync. If a
        // peer vanished between two BlueZ snapshots, cancel its outstanding
        // authorization request immediately instead of leaving Agent1 blocked
        // until its timeout.
        let previous_prompts = self.desktop.bluetooth.pending_pairing_prompts().to_vec();
        let previous_device_ids: std::collections::BTreeSet<String> = self
            .desktop
            .bluetooth
            .devices()
            .iter()
            .map(|device| device.id.clone())
            .collect();
        let previously_paired: std::collections::BTreeSet<String> = self
            .desktop
            .bluetooth
            .devices()
            .iter()
            .filter(|device| device.paired)
            .map(|device| device.id.clone())
            .collect();
        self.desktop.bluetooth.replace(adapters, devices);

        let stale_device_ids: std::collections::BTreeSet<String> = previous_prompts
            .iter()
            .filter(|prompt| {
                !self
                    .desktop
                    .bluetooth
                    .devices()
                    .iter()
                    .any(|device| device.id == prompt.device_id)
            })
            .map(|prompt| prompt.device_id.clone())
            .collect();

        if let Some(broker) = self.bluetooth_pairing_broker.as_ref() {
            for device_id in stale_device_ids {
                broker.cancel_device(&device_id);
            }
        }
        if let Some(permissions) = self.bluetooth_service_permissions.as_ref() {
            let current: std::collections::BTreeSet<&str> = self
                .desktop
                .bluetooth
                .devices()
                .iter()
                .map(|device| device.id.as_str())
                .collect();
            // Policies are keyed by session-local object paths. Discard them
            // both when the BlueZ object disappears and when pairing is removed;
            // a stale grant must never survive an unpair/re-pair lifecycle.
            for previous_id in previous_device_ids {
                let still_paired = self
                    .desktop
                    .bluetooth
                    .devices()
                    .iter()
                    .any(|device| device.id == previous_id && device.paired);
                if !current.contains(previous_id.as_str())
                    || (previously_paired.contains(&previous_id) && !still_paired)
                {
                    permissions.remove_device(&previous_id);
                }
            }
        }

        self.sync_bluetooth_dock_status();
    }

    fn sync_bluetooth_dock_status(&mut self) {
        let inventory = &self.desktop.bluetooth;
        let mut status = self.desktop.system_status.bluetooth();
        status.available = inventory.available();
        status.enabled = inventory.powered_adapter_count() > 0;
        status.connected_devices = inventory.connected_device_count().min(u16::MAX as usize) as u16;
        self.desktop.system_status.set_bluetooth(status);
        self.publish_dock_system_status();
    }
}
