// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral keyboard layout catalogue and selection service.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        mpsc::{self, Receiver, Sender},
    },
};

use aurea_desktop_api::input::keyboard::{
    KeyboardLayoutApplyResult, KeyboardLayoutChange, KeyboardLayoutError, KeyboardLayoutHintSource,
    KeyboardLayoutId, KeyboardLayoutInfo, KeyboardLayoutManager, KeyboardLayoutSelection,
    KeyboardLayoutSuggestion,
};

/// AureaOS-owned layout selection state.
///
/// The service deliberately does not compile or apply XKB keymaps. That is a
/// platform/compositor adapter responsibility; this core owns the validated
/// catalogue, user choice and change notifications.
pub struct KeyboardLayoutService {
    layouts: Vec<KeyboardLayoutInfo>,
    state: Mutex<LayoutState>,
}

struct LayoutState {
    selection: KeyboardLayoutSelection,
    subscribers: Vec<Sender<KeyboardLayoutChange>>,
    result_subscribers: Vec<Sender<KeyboardLayoutApplyResult>>,
    pending: BTreeMap<u64, KeyboardLayoutId>,
    next_request_id: u64,
}

impl KeyboardLayoutService {
    /// Creates a service from layouts actually available on the platform.
    ///
    /// The caller must populate the catalogue from the installed XKB data
    /// provider; this service never invents or assumes installed layouts.
    pub fn new(
        layouts: Vec<KeyboardLayoutInfo>,
        initial: KeyboardLayoutId,
    ) -> Result<Self, KeyboardLayoutError> {
        if layouts.is_empty() || !layouts.iter().any(|entry| entry.id == initial) {
            return Err(KeyboardLayoutError::Unavailable);
        }
        if layouts
            .iter()
            .any(|entry| entry.display_name.trim().is_empty())
        {
            return Err(KeyboardLayoutError::InvalidConfiguration);
        }

        Ok(Self {
            layouts,
            state: Mutex::new(LayoutState {
                selection: KeyboardLayoutSelection {
                    active: initial,
                    device_override: None,
                },
                subscribers: Vec::new(),
                result_subscribers: Vec::new(),
                pending: BTreeMap::new(),
                next_request_id: 1,
            }),
        })
    }

    fn layout_for_language(&self, language: &str) -> Option<&KeyboardLayoutInfo> {
        self.layouts.iter().find(|layout| {
            layout.language_tag.as_deref().is_some_and(|tag| {
                tag.split(['-', '_'])
                    .next()
                    .is_some_and(|part| part.eq_ignore_ascii_case(language))
            }) || layout.id.layout().eq_ignore_ascii_case(language)
        })
    }
}

impl KeyboardLayoutManager for KeyboardLayoutService {
    fn available_layouts(&self) -> Vec<KeyboardLayoutInfo> {
        self.layouts.clone()
    }

    fn suggested_layouts(&self, system_locale: Option<&str>) -> Vec<KeyboardLayoutSuggestion> {
        let Some(language) = system_locale
            .and_then(|locale| locale.split(['-', '_', '.']).next())
            .filter(|value| !value.is_empty())
        else {
            return Vec::new();
        };
        self.layout_for_language(language)
            .map(|layout| {
                vec![KeyboardLayoutSuggestion {
                    layout: layout.id.clone(),
                    source: KeyboardLayoutHintSource::SystemLocale,
                }]
            })
            .unwrap_or_default()
    }

    fn active_selection(&self) -> KeyboardLayoutSelection {
        self.state
            .lock()
            .map(|state| state.selection.clone())
            .unwrap_or_else(|_| KeyboardLayoutSelection {
                active: self.layouts[0].id.clone(),
                device_override: None,
            })
    }

    fn pending_layouts(&self) -> Vec<KeyboardLayoutId> {
        self.state
            .lock()
            .map(|state| state.pending.values().cloned().collect())
            .unwrap_or_default()
    }

    fn select_layout(&self, layout: KeyboardLayoutId) -> Result<(), KeyboardLayoutError> {
        if !self.layouts.iter().any(|entry| entry.id == layout) {
            return Err(KeyboardLayoutError::Unavailable);
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| KeyboardLayoutError::BackendFailure)?;
        // Selecting the currently active layout is a no-op only when no
        // other change is in flight. If a different layout is pending, the
        // user may have changed their mind; queue the active layout again so
        // the compositor applies requests in order and the final choice wins.
        if (state.pending.is_empty() && state.selection.active == layout)
            || state.pending.values().any(|pending| pending == &layout)
        {
            return Ok(());
        }
        let request_id = state.next_request_id;
        state.next_request_id = state
            .next_request_id
            .checked_add(1)
            .ok_or(KeyboardLayoutError::BackendFailure)?;
        state.pending.insert(request_id, layout.clone());
        let mut selection = state.selection.clone();
        selection.active = layout;
        let change = KeyboardLayoutChange {
            request_id,
            selection,
        };
        state
            .subscribers
            .retain(|subscriber| subscriber.send(change.clone()).is_ok());
        if state.subscribers.is_empty() {
            state.pending.remove(&request_id);
            return Err(KeyboardLayoutError::BackendFailure);
        }
        Ok(())
    }

    fn subscribe(&self) -> Receiver<KeyboardLayoutChange> {
        let (sender, receiver) = mpsc::channel();
        if let Ok(mut state) = self.state.lock() {
            state.subscribers.push(sender);
        }
        receiver
    }

    fn complete_layout_change(
        &self,
        request_id: u64,
        result: Result<(), KeyboardLayoutError>,
    ) -> Result<(), KeyboardLayoutError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| KeyboardLayoutError::BackendFailure)?;
        let layout = state
            .pending
            .remove(&request_id)
            .ok_or(KeyboardLayoutError::Unavailable)?;
        if result.is_ok() {
            state.selection.active = layout.clone();
        }
        let acknowledgement = KeyboardLayoutApplyResult {
            request_id,
            layout,
            result,
        };
        state
            .result_subscribers
            .retain(|subscriber| subscriber.send(acknowledgement.clone()).is_ok());
        Ok(())
    }

    fn subscribe_results(&self) -> Receiver<KeyboardLayoutApplyResult> {
        let (sender, receiver) = mpsc::channel();
        if let Ok(mut state) = self.state.lock() {
            state.result_subscribers.push(sender);
        }
        receiver
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(code: &str, name: &str, language: &str) -> KeyboardLayoutInfo {
        KeyboardLayoutInfo {
            id: KeyboardLayoutId::new(code, None).unwrap(),
            display_name: name.to_owned(),
            language_tag: Some(language.to_owned()),
        }
    }

    fn service() -> KeyboardLayoutService {
        KeyboardLayoutService::new(
            vec![
                layout("it", "Italiano", "it-IT"),
                layout("us", "English (US)", "en-US"),
                layout("de", "Deutsch", "de-DE"),
            ],
            KeyboardLayoutId::new("it", None).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn rejects_initial_layout_missing_from_real_catalogue() {
        let result = KeyboardLayoutService::new(
            vec![layout("it", "Italiano", "it-IT")],
            KeyboardLayoutId::new("us", None).unwrap(),
        );
        assert!(matches!(result, Err(KeyboardLayoutError::Unavailable)));
    }

    #[test]
    fn locale_suggestion_is_only_a_suggestion() {
        let service = service();
        let suggestions = service.suggested_layouts(Some("de-DE.UTF-8"));
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].layout.layout(), "de");
        assert_eq!(service.active_selection().active.layout(), "it");
    }

    #[test]
    fn selection_notifies_subscribers_and_rejects_unknown_layouts() {
        let service = service();
        let changes = service.subscribe();
        let results = service.subscribe_results();
        let us = KeyboardLayoutId::new("us", None).unwrap();
        service.select_layout(us.clone()).unwrap();
        let change = changes.recv().unwrap();
        assert_eq!(change.selection.active, us);
        assert_eq!(service.active_selection().active.layout(), "it");
        service
            .complete_layout_change(change.request_id, Ok(()))
            .unwrap();
        assert_eq!(results.recv().unwrap().result, Ok(()));
        assert_eq!(service.active_selection().active, us);
        assert_eq!(
            service.select_layout(KeyboardLayoutId::new("fr", None).unwrap()),
            Err(KeyboardLayoutError::Unavailable)
        );
    }

    #[test]
    fn rejected_compositor_change_keeps_previous_active_layout() {
        let service = service();
        let changes = service.subscribe();
        let results = service.subscribe_results();
        service
            .select_layout(KeyboardLayoutId::new("de", None).unwrap())
            .unwrap();
        let change = changes.recv().unwrap();
        service
            .complete_layout_change(change.request_id, Err(KeyboardLayoutError::BackendFailure))
            .unwrap();
        let result = results.recv().unwrap();
        assert_eq!(result.result, Err(KeyboardLayoutError::BackendFailure));
        assert_eq!(service.active_selection().active.layout(), "it");
    }

    #[test]
    fn selecting_active_layout_again_reverts_a_different_pending_change() {
        let service = service();
        let changes = service.subscribe();
        let results = service.subscribe_results();

        service
            .select_layout(KeyboardLayoutId::new("de", None).unwrap())
            .unwrap();
        let first = changes.recv().unwrap();
        assert_eq!(first.selection.active.layout(), "de");

        // The active state is still Italian until the first compositor ACK.
        // Re-selecting it must queue a second request rather than silently
        // leaving the German request as the eventual active layout.
        service
            .select_layout(KeyboardLayoutId::new("it", None).unwrap())
            .unwrap();
        let second = changes.recv().unwrap();
        assert!(second.request_id > first.request_id);
        assert_eq!(second.selection.active.layout(), "it");

        service
            .complete_layout_change(first.request_id, Ok(()))
            .unwrap();
        service
            .complete_layout_change(second.request_id, Ok(()))
            .unwrap();
        assert_eq!(results.recv().unwrap().layout.layout(), "de");
        assert_eq!(results.recv().unwrap().layout.layout(), "it");
        assert_eq!(service.active_selection().active.layout(), "it");
    }

    #[test]
    fn selecting_current_layout_does_not_emit_duplicate_change() {
        let service = service();
        let changes = service.subscribe();
        service
            .select_layout(KeyboardLayoutId::new("it", None).unwrap())
            .unwrap();
        assert!(changes.try_recv().is_err());
    }
}
