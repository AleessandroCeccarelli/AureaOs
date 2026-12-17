// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! clipboard responsibilities for the Shell runtime.

use super::*;


/// One trusted application permission row for the Clipboard settings surface.
///
/// The stable application ID is intentionally used as the display identifier
/// until the installation catalog exposes a verified localized display name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardApplicationGrant {
    pub application_id: aurea_desktop_api::application::ApplicationId,
    pub grant_id: aurea_desktop_api::application::PermissionGrantId,
    pub capability: aurea_desktop_api::application::ApplicationCapability,
    pub scope: aurea_desktop_api::application::PermissionScope,
    pub created_unix_seconds: u64,
    pub expires_unix_seconds: Option<u64>,
    pub revoked_unix_seconds: Option<u64>,
}

impl ShellRuntime {
    /// Attaches the broker's trusted cross-application administration surface.
    /// This handle is retained only by Shell and is never placed in app contexts.
    pub(crate) fn attach_clipboard_permission_administration(
        &mut self,
        administration: Arc<dyn aurea_desktop_api::application::PermissionBrokerAdministration>,
    ) {
        self.clipboard_permission_administration = Some(administration);
    }

    /// Lists Clipboard-specific grants across installed applications for trusted Settings UI.
    ///
    /// The stable application ID is shown as the identifier; this layer never
    /// substitutes a desktop-file name or process basename for verified metadata.
    pub fn clipboard_application_grants(
        &self,
    ) -> Result<Vec<ClipboardApplicationGrant>, aurea_desktop_api::application::PermissionBrokerError> {
        use aurea_desktop_api::application::ApplicationCapability as Capability;

        let records = self.clipboard_permission_administration
            .as_ref()
            .ok_or(aurea_desktop_api::application::PermissionBrokerError::StorageUnavailable)?
            .list_all_grants()?;
        Ok(records.into_iter()
            .filter(|record| matches!(
                record.capability,
                Capability::ClipboardRead
                    | Capability::ClipboardWrite
                    | Capability::ClipboardHistoryRead
                    | Capability::ClipboardHistoryClear
            ))
            .map(|record| ClipboardApplicationGrant {
                application_id: record.application_id,
                grant_id: record.id,
                capability: record.capability,
                scope: record.scope,
                created_unix_seconds: record.created_unix_seconds,
                expires_unix_seconds: record.expires_unix_seconds,
                revoked_unix_seconds: record.revoked_unix_seconds,
            })
            .collect())
    }

    /// Revokes one grant only within the explicitly named installed application.
    pub fn revoke_clipboard_application_grant(
        &self,
        application_id: &aurea_desktop_api::application::ApplicationId,
        grant_id: aurea_desktop_api::application::PermissionGrantId,
    ) -> Result<(), aurea_desktop_api::application::PermissionBrokerError> {
        use aurea_desktop_api::application::ApplicationCapability as Capability;

        let administration = self.clipboard_permission_administration
            .as_ref()
            .ok_or(aurea_desktop_api::application::PermissionBrokerError::StorageUnavailable)?;
        let record = administration.list_all_grants()?
            .into_iter()
            .find(|record| &record.application_id == application_id && record.id == grant_id)
            .ok_or(aurea_desktop_api::application::PermissionBrokerError::GrantNotFound)?;
        if !matches!(
            record.capability,
            Capability::ClipboardRead
                | Capability::ClipboardWrite
                | Capability::ClipboardHistoryRead
                | Capability::ClipboardHistoryClear
        ) {
            return Err(aurea_desktop_api::application::PermissionBrokerError::PermissionDenied);
        }
        administration.revoke_application_grant(application_id, grant_id, record.capability)
    }

    /// Attaches the durable preferences archive and restores only user choices.
    pub(crate) fn attach_clipboard_preferences_store(
        &mut self,
        store: crate::clipboard_preferences_store::ClipboardPreferencesStore,
    ) {
        self.clipboard_history_settings = store.settings();
        self.clipboard_preferences_store = Some(store);
    }

    /// Returns the active Clipboard History preferences shown by System Settings.
    pub fn clipboard_history_settings(&self) -> crate::desktop::ClipboardHistorySettings {
        self.clipboard_history_settings
    }

    /// Persists a preference change, applies the matching service policy, then
    /// publishes the new Shell snapshot. A rejected policy restores the previous
    /// durable record so Settings never advertises an unapplied choice.
    fn commit_clipboard_history_settings(
        &mut self,
        settings: crate::desktop::ClipboardHistorySettings,
    ) -> Result<(), ClipboardError> {
        let previous = self.clipboard_history_settings;
        let service = self
            .clipboard_service
            .as_ref()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        let store = self
            .clipboard_preferences_store
            .as_mut()
            .ok_or(ClipboardError::ProviderUnavailable)?;
        // Apply the policy before publishing the durable preference. If the
        // archive commit fails, restore the previous service policy so the
        // running session and the persisted settings cannot silently diverge.
        service.set_history_policy(settings.service_policy())?;
        if store.save(settings).is_err() {
            if let Err(rollback_error) = service.set_history_policy(previous.service_policy()) {
                eprintln!(
                    "AureaOS: Clipboard policy rollback failed after preference storage error: {rollback_error:?}"
                );
            }
            return Err(ClipboardError::ProviderUnavailable);
        }
        self.clipboard_history_settings = settings;
        Ok(())
    }

    /// Enables or disables session-only Clipboard History.
    ///
    /// Turning history off first removes retained data, then commits the
    /// preference and service policy. No setting can enable content persistence.
    pub fn set_clipboard_history_enabled(&mut self, enabled: bool) -> Result<(), ClipboardError> {
        let mut settings = self.clipboard_history_settings;
        settings.set_enabled(enabled);
        if !enabled {
            self.clipboard_service
                .as_ref()
                .ok_or(ClipboardError::ProviderUnavailable)?
                .clear_history()?;
        }
        self.commit_clipboard_history_settings(settings)?;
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
        self.commit_clipboard_history_settings(settings)
    }

    /// Changes session-history retention without enabling durable persistence.
    pub fn set_clipboard_history_retention(
        &mut self,
        retention: crate::desktop::ClipboardHistoryRetention,
    ) -> Result<(), ClipboardError> {
        let mut settings = self.clipboard_history_settings;
        settings.set_retention(retention);
        self.commit_clipboard_history_settings(settings)
    }

    pub(crate) fn attach_clipboard_service(&mut self, service: Arc<ClipboardService>) {
        if let Err(error) = service.set_history_policy(self.clipboard_history_settings.service_policy()) {
            eprintln!("AureaOS: saved Clipboard preferences could not be applied: {error:?}");
        }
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
