// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! clipboard responsibilities for the Shell runtime.

use super::*;

impl ShellRuntime {
    /// Attaches the durable preferences archive and restores only user choices.\n    pub(crate) fn attach_clipboard_preferences_store(\n        &mut self,\n        store: crate::clipboard_preferences_store::ClipboardPreferencesStore,\n    ) {\n        self.clipboard_history_settings = store.settings();\n        self.clipboard_preferences_store = Some(store);\n    }\n\n    /// Returns the active Clipboard History preferences shown by System Settings.
    pub fn clipboard_history_settings(&self) -> crate::desktop::ClipboardHistorySettings {
        self.clipboard_history_settings
    }

    /// Enables or disables session-only Clipboard History.
    ///
    /// The service policy is applied before the Shell preference changes, so a
    /// rejected update never leaves the UI claiming a state that is not active.
    pub fn set_clipboard_history_enabled(&mut self, enabled: bool) -> Result<(), ClipboardError> {
        let mut settings = self.clipboard_history_settings;
        settings.set_enabled(enabled);
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        // Turning history off is also an explicit privacy action: remove every
        // retained record before publishing the disabled preference. This
        // prevents old entries from reappearing if the user enables it later.
        if !enabled {
            service.clear_history()?;
        }
        service.set_history_policy(settings.service_policy())?;
        self.clipboard_history_settings = settings;
        self.last_clipboard_history_badge_refresh = None;
        self.refresh_clipboard_history_dock_badge();
        Ok(())
    }

    /// Changes the maximum retained item count, clamped to the platform limit.
    pub fn set_clipboard_history_maximum_entries(
        &mut self,
        maximum_entries: u16,
    ) -> Result<(), ClipboardError> {
        let mut settings = self.clipboard_history_settings;
        settings.set_maximum_entries(maximum_entries);
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        service.set_history_policy(settings.service_policy())?;
        self.clipboard_history_settings = settings;
        Ok(())
    }

    /// Changes session-history retention without enabling durable persistence.
    pub fn set_clipboard_history_retention(
        &mut self,
        retention: crate::desktop::ClipboardHistoryRetention,
    ) -> Result<(), ClipboardError> {
        let mut settings = self.clipboard_history_settings;
        settings.set_retention(retention);
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        service.set_history_policy(settings.service_policy())?;
        self.clipboard_history_settings = settings;
        Ok(())
    }
    pub(crate) fn attach_clipboard_service(&mut self, service: Arc<ClipboardService>) {
        self.clipboard_service = Some(service);
    }

    /// Returns the shared clipboard provider handle for trusted Shell clients.
    pub fn clipboard_service(&self) -> Option<Arc<ClipboardService>> {
        self.clipboard_service.as_ref().map(Arc::clone)
    }

    /// Subscribes to clipboard client lifecycle and permission changes.
    ///
    /// The Shell can use this stream to present per-application clipboard
    /// permission controls without exposing the provider to client processes.
    pub fn subscribe_clipboard_client_events(
        &self,
    ) -> Option<std::sync::mpsc::Receiver<ClipboardClientEvent>> {
        self.clipboard_service
            .as_ref()
            .map(|service| service.subscribe_client_events())
    }

    /// Returns one application's current clipboard grants to trusted Shell UI.
    pub fn clipboard_client_permissions(
        &self,
        client: ClipboardClientId,
    ) -> Result<(ClipboardPermission, ClipboardPermission), ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        aurea_desktop_api::clipboard::ClipboardProvider::client_permissions(
            service.as_ref(),
            client,
        )
    }

    /// Updates one application's clipboard grants from trusted Shell UI.
    pub fn set_clipboard_client_permissions(
        &self,
        client: ClipboardClientId,
        read: ClipboardPermission,
        write: ClipboardPermission,
    ) -> Result<bool, ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        aurea_desktop_api::clipboard::ClipboardProvider::set_client_permissions(
            service.as_ref(),
            client,
            read,
            write,
        )
    }

    /// Updates the user-selected history policy through the central clipboard service.
    ///
    /// The history engine validates persistence mode against the configured store;
    /// a failed update leaves the previous policy active.
    pub fn set_clipboard_history_policy(
        &self,
        policy: aurea_desktop_api::clipboard::ClipboardHistoryPolicy,
    ) -> Result<(), ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        service.set_history_policy(policy)
    }

    /// Lists bounded clipboard-history metadata for trusted Shell presentation.
    pub fn clipboard_history(
        &self,
        query: aurea_desktop_api::clipboard::ClipboardHistoryQuery,
    ) -> Result<Vec<aurea_desktop_api::clipboard::ClipboardHistoryEntry>, ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        service.history(query)
    }

    /// Reads one representation for a trusted Shell history action.
    pub fn read_clipboard_history(
        &self,
        entry: aurea_desktop_api::clipboard::ClipboardHistoryEntryId,
        mime_type: &aurea_desktop_api::clipboard::ClipboardMimeType,
    ) -> Result<Vec<u8>, ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        service.read_history(entry, mime_type)
    }

    /// Restores a retained representation as the active system clipboard selection.
    ///
    /// The Clipboard service publishes it as an ephemeral offer, preventing a
    /// restore action from duplicating the retained history record.
    pub fn restore_clipboard_history(
        &self,
        entry: aurea_desktop_api::clipboard::ClipboardHistoryEntryId,
        mime_type: &aurea_desktop_api::clipboard::ClipboardMimeType,
    ) -> Result<aurea_desktop_api::clipboard::ClipboardOfferId, ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        service.restore_history(entry, mime_type)
    }

    /// Removes every retained item without changing the active selection.
    pub fn refresh_clipboard_history_dock_badge(&mut self) {
        // The Shell loop wakes every 50 ms; history metadata can involve a
        // bounded store scan, so avoid repeating that work on every tick.
        const REFRESH_INTERVAL: Duration = Duration::from_millis(500);
        let now = Instant::now();
        if self
            .last_clipboard_history_badge_refresh
            .is_some_and(|last| now.saturating_duration_since(last) < REFRESH_INTERVAL)
        {
            return;
        }
        self.last_clipboard_history_badge_refresh = Some(now);

        let entries = self
            .clipboard_service
            .as_ref()
            .and_then(|service| {
                service
                    .history(aurea_desktop_api::clipboard::ClipboardHistoryQuery {
                        before: None,
                        limit: 500,
                    })
                    .ok()
            })
            .unwrap_or_default();
        let count = entries.len();
        if let Some(controller) = self.clipboard_history_controller.as_ref() {
            controller.set_settings(
                self.clipboard_history_settings.enabled(),
                self.clipboard_history_settings.maximum_entries(),
                self.clipboard_history_settings.retention().seconds(),
            );
            let presentation = entries
                .iter()
                .take(aurea_desktop_api::desktop_interaction::MAX_CLIPBOARD_HISTORY_PRESENTATION_ENTRIES)
                .map(|entry| {
                    aurea_desktop_api::desktop_interaction::ClipboardHistoryPresentationEntry {
                        id: entry.id.value(),
                        created_at_unix_millis: entry.created_at_unix_millis,
                        mime_types: entry.mime_types.iter().map(|mime| mime.as_str().to_owned()).collect(),
                        content_bytes: entry.content_bytes,
                        text_preview: entry.text_preview.clone(),
                    }
                })
                .collect();
            controller.set_entries(presentation);
        }
        self.desktop.dock.set_clipboard_history_entries(count);
    }

    pub fn clear_clipboard_history(&self) -> Result<(), ClipboardError> {
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        service.clear_history()
    }
}
