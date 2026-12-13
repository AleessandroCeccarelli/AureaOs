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
            let settings_section = match self.desktop.settings.category() {
                crate::desktop::SettingsCategory::General => aurea_desktop_api::desktop_interaction::SettingsSection::General,
                crate::desktop::SettingsCategory::Appearance => aurea_desktop_api::desktop_interaction::SettingsSection::Appearance,
                crate::desktop::SettingsCategory::DisplayVideo => aurea_desktop_api::desktop_interaction::SettingsSection::DisplayVideo,
                crate::desktop::SettingsCategory::Network => aurea_desktop_api::desktop_interaction::SettingsSection::Network,
                crate::desktop::SettingsCategory::BluetoothDevices => aurea_desktop_api::desktop_interaction::SettingsSection::BluetoothDevices,
                crate::desktop::SettingsCategory::Sound => aurea_desktop_api::desktop_interaction::SettingsSection::Sound,
                crate::desktop::SettingsCategory::Power => aurea_desktop_api::desktop_interaction::SettingsSection::Power,
                crate::desktop::SettingsCategory::KeyboardMouseTouchpad => aurea_desktop_api::desktop_interaction::SettingsSection::KeyboardMouseTouchpad,
                crate::desktop::SettingsCategory::WindowManagement => aurea_desktop_api::desktop_interaction::SettingsSection::WindowManagement,
                crate::desktop::SettingsCategory::PrivacySecurity => aurea_desktop_api::desktop_interaction::SettingsSection::PrivacySecurity,
                crate::desktop::SettingsCategory::Accessibility => aurea_desktop_api::desktop_interaction::SettingsSection::Accessibility,
                crate::desktop::SettingsCategory::About => aurea_desktop_api::desktop_interaction::SettingsSection::About,
            };
            interactions.set_settings_section(settings_section);
            self.poll_network_status();
            self.sync_dock_windows();
            self.publish_dock_system_status();
            self.poll_text_insertion_results();
        }

        Ok(())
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
