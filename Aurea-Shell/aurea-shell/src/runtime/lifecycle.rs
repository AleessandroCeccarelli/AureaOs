// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! lifecycle responsibilities for the Shell runtime.

use super::*;

impl ShellRuntime {
    pub fn start(&mut self) -> Result<(), ShellError> {
        self.lifecycle.start()?;

        if let Err(error) = self.session.activate() {
            self.lifecycle.stop()?;
            return Err(error);
        }

        Ok(())
    }

    /// Runs the event loop until shutdown is requested or the channel closes.
    pub fn run_event_loop(&mut self, receiver: Receiver<ShellEvent>) -> Result<(), ShellError> {
        let (_sender, interactions) =
            aurea_desktop_api::desktop_interaction::desktop_interaction_channel();
        self.run_event_loop_with_interactions(receiver, interactions)
    }

    /// Runs the Shell with the canonical session accessibility provider connected.
    pub fn run_event_loop_with_accessibility(
        &mut self,
        receiver: Receiver<ShellEvent>,
        interactions: DesktopInteractionReceiver,
        accessibility: &dyn aurea_desktop_api::accessibility::AccessibilityProvider,
        appearance: aurea_desktop_api::appearance::AppearanceController,
    ) -> Result<(), ShellError> {
        self.connect_accessibility_provider(accessibility, appearance);
        self.run_event_loop_with_interactions(receiver, interactions)
    }

    /// Runs the shell loop while also receiving compositor-originated actions.
    pub fn run_event_loop_with_interactions(
        &mut self,
        receiver: Receiver<ShellEvent>,
        interactions: DesktopInteractionReceiver,
    ) -> Result<(), ShellError> {
        self.desktop_selection = interactions.selection_controller();
        self.power_confirmation = interactions.power_confirmation_controller();
        self.locale_preference = interactions.locale_preference_controller();
        self.active_locale = interactions.active_locale_controller();
        self.active_locale
            .set(self.desktop.settings.locale().language_tag());

        while self.state() == ShellState::Running {
            match receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(event) => self.handle_event(event)?,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.stop()?,
            }

            self.poll_accessibility_updates();
            self.receive_power_requests();
            self.receive_power_result();
            self.publish_power_confirmation();

            while let Ok(interaction) = interactions.try_recv() {
                self.handle_desktop_interaction(interaction);
            }
            let settings_section = self.desktop.settings.category().api_section();
            interactions.set_settings_section(settings_section);
            self.poll_network_status();
            self.poll_bluetooth_status();
            self.poll_bluetooth_inventory();
            self.poll_bluetooth_command_results();
            self.poll_bluetooth_pairing_prompts();
            self.publish_bluetooth_settings_snapshot(&interactions.bluetooth_settings_controller());
            self.sync_dock_windows();
            self.publish_dock_system_status();
            self.poll_text_insertion_results();
        }

        Ok(())
    }

    /// Publishes a bounded, technology-independent Bluetooth page snapshot.
    fn publish_bluetooth_settings_snapshot(
        &self,
        controller: &aurea_desktop_api::desktop_interaction::BluetoothSettingsController,
    ) {
        use aurea_desktop_api::desktop_interaction::{
            BluetoothAdapterPresentation, BluetoothDevicePresentation, BluetoothPairingPresentationKind,
            BluetoothServiceAccess, BluetoothSettingsPresentation,
        };

        let inventory = &self.desktop.bluetooth;
        let adapters = inventory.adapters().iter().map(|adapter| BluetoothAdapterPresentation {
            id: adapter.id.clone(),
            name: adapter.name.clone().unwrap_or_else(|| "Bluetooth adapter".to_owned()),
            powered: adapter.powered,
            discoverable: adapter.discoverable,
            discovering: adapter.discovering,
        }).collect();

        let devices = inventory.devices().iter().map(|device| BluetoothDevicePresentation {
            id: device.id.clone(),
            name: device.name.clone().unwrap_or_else(|| "Unknown device".to_owned()),
            paired: device.paired,
            connected: device.connected,
            trusted: device.trusted,
            service_uuids: device.service_uuids.clone(),
            service_access: device.service_uuids.iter().map(|uuid| {
                let access = self.bluetooth_service_permissions.as_ref()
                    .map(|permissions| permissions.permission(&device.id, uuid))
                    .unwrap_or_default();
                let access = match access {
                    aurea_system_status::BluetoothServicePermission::Ask => BluetoothServiceAccess::Ask,
                    aurea_system_status::BluetoothServicePermission::Allow => BluetoothServiceAccess::Allow,
                    aurea_system_status::BluetoothServicePermission::Block => BluetoothServiceAccess::Block,
                };
                (uuid.clone(), access)
            }).collect(),
        }).collect();

        let pending_pairings = inventory.pending_pairing_prompts().iter().map(|prompt| {
            let kind = match &prompt.kind {
                crate::desktop::BluetoothPairingPromptKind::RequestPinCode =>
                    BluetoothPairingPresentationKind::RequestPinCode,
                crate::desktop::BluetoothPairingPromptKind::RequestPasskey =>
                    BluetoothPairingPresentationKind::RequestPasskey,
                crate::desktop::BluetoothPairingPromptKind::ConfirmPasskey { passkey } =>
                    BluetoothPairingPresentationKind::ConfirmPasskey { passkey: *passkey },
                crate::desktop::BluetoothPairingPromptKind::AuthorizePairing =>
                    BluetoothPairingPresentationKind::AuthorizePairing,
                crate::desktop::BluetoothPairingPromptKind::AuthorizeService { uuid } =>
                    BluetoothPairingPresentationKind::AuthorizeService { uuid: uuid.clone() },
                crate::desktop::BluetoothPairingPromptKind::DisplayPasskey { passkey, entered } =>
                    BluetoothPairingPresentationKind::DisplayPasskey { passkey: *passkey, entered: *entered },
                crate::desktop::BluetoothPairingPromptKind::DisplayPinCode { pin_code } =>
                    BluetoothPairingPresentationKind::DisplayPinCode { pin_code: pin_code.clone() },
            };
            (prompt.request_id, prompt.device_id.clone(), kind)
        }).collect();

        controller.set(BluetoothSettingsPresentation {
            available: inventory.available(),
            adapters,
            devices,
            pending_pairings,
        });
    }

    /// Publishes only the semantic power action and lifecycle state to the compositor.
    pub fn handle_event(&mut self, event: ShellEvent) -> Result<(), ShellError> {
        match dispatcher::dispatch(event) {
            RuntimeCommand::LockSession => self.session.lock(),
            RuntimeCommand::UnlockSession => self.session.unlock(),
            RuntimeCommand::Shutdown => self.stop(),
        }
    }

    /// Stops the desktop session and then the runtime.
    pub fn stop(&mut self) -> Result<(), ShellError> {
        match self.session.state() {
            SessionState::Active | SessionState::Locked => {
                self.session.stop()?;
                self.session.finish_stop()?;
            }
            SessionState::Stopping => {
                self.session.finish_stop()?;
            }
            SessionState::Stopped => {}
            SessionState::Starting => {
                return Err(ShellError::InvalidLifecycleTransition(
                    "Session cannot stop before activation",
                ));
            }
        }

        // Dropping pending responses cancels requests that have not yet been delivered.
        self.pending_text_insertions.clear();
        self.lifecycle.stop()
    }
}
