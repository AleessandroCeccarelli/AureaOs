// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Software-managed keyboard layout selection contracts.

use std::sync::mpsc::Receiver;

use super::PhysicalKeyIdentity;
use crate::input::DeviceInstanceId;

/// A layout change queued for compositor-thread application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardLayoutChange {
    pub request_id: u64,
    pub selection: KeyboardLayoutSelection,
}

/// Acknowledgement emitted after the compositor attempts to apply a layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardLayoutApplyResult {
    pub request_id: u64,
    pub layout: KeyboardLayoutId,
    pub result: Result<(), KeyboardLayoutError>,
}

/// Stable XKB-compatible layout identifier, for example "it" or "us".
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyboardLayoutId {
    layout: String,
    variant: Option<String>,
}

impl KeyboardLayoutId {
    /// Creates a layout identifier after validating its basic syntax.
    pub fn new(layout: impl Into<String>, variant: Option<String>) -> Option<Self> {
        let layout = layout.into();
        if layout.is_empty()
            || !layout
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
            || variant.as_ref().is_some_and(|value| {
                value.is_empty()
                    || !value
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
            })
        {
            return None;
        }

        Some(Self { layout, variant })
    }

    pub fn layout(&self) -> &str {
        &self.layout
    }

    pub fn variant(&self) -> Option<&str> {
        self.variant.as_deref()
    }
}

/// User-visible information about an available software layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardLayoutInfo {
    pub id: KeyboardLayoutId,
    pub display_name: String,
    pub language_tag: Option<String>,
}

/// Origin of a non-binding layout suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardLayoutHintSource {
    SystemLocale,
    DeviceMetadata,
    PreviousUserChoice,
    VendorExtension,
}

/// A suggested layout. Suggestions must be confirmed before they are applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardLayoutSuggestion {
    pub layout: KeyboardLayoutId,
    pub source: KeyboardLayoutHintSource,
}

/// User-selected input source and optional device override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardLayoutSelection {
    pub active: KeyboardLayoutId,
    pub device_override: Option<(super::super::InputDeviceId, KeyboardLayoutId)>,
}

/// Immutable keyboard-layout data prepared for the System Settings renderer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyboardLayoutSettingsSnapshot {
    pub available: Vec<KeyboardLayoutInfo>,
    pub active: Option<KeyboardLayoutSelection>,
    pub pending: Vec<KeyboardLayoutId>,
    pub suggestions: Vec<KeyboardLayoutSuggestion>,
    /// Zero-based page currently displayed by System Settings.
    pub page: usize,
    /// Current confirmed catalogue filter; empty means the complete catalogue.
    pub search_query: String,
    /// Last physically identified keyboard geometry; absent until identification.
    pub physical_geometry: Option<KeyboardGeometry>,
    /// Connected physical keyboards, kept separate rather than collapsed into one geometry.
    pub physical_keyboards: Vec<PhysicalKeyboardInfo>,
    /// Runtime identity of the keyboard currently selected for physical preview.
    pub selected_physical_keyboard: Option<super::super::InputDeviceId>,
}

/// A family of XKB entries sharing one base layout identifier.
/// Variants remain separate selectable entries; grouping never merges them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardLayoutFamily {
    pub layout: String,
    pub entries: Vec<KeyboardLayoutInfo>,
}

impl KeyboardLayoutSettingsSnapshot {
    /// Returns catalogue entries matching a user's search text.
    ///
    /// Search covers the visible name, XKB layout/variant identifiers and
    /// optional language tag. Matching is case-insensitive and does not
    /// mutate or reorder the authoritative catalogue.
    pub fn search(&self, query: &str) -> Vec<KeyboardLayoutInfo> {
        let query = query.trim();
        if query.is_empty() {
            return self.available.clone();
        }
        let query = query.to_lowercase();
        self.available
            .iter()
            .filter(|entry| {
                entry.display_name.to_lowercase().contains(&query)
                    || entry.id.layout().to_lowercase().contains(&query)
                    || entry
                        .id
                        .variant()
                        .is_some_and(|variant| variant.to_lowercase().contains(&query))
                    || entry
                        .language_tag
                        .as_ref()
                        .is_some_and(|tag| tag.to_lowercase().contains(&query))
            })
            .cloned()
            .collect()
    }

    /// Groups entries by their base XKB layout while preserving catalogue order.
    /// Every variant remains an independent entry inside its family.
    pub fn families(&self, query: &str) -> Vec<KeyboardLayoutFamily> {
        let mut families: Vec<KeyboardLayoutFamily> = Vec::new();
        for entry in self.search(query) {
            if let Some(family) = families
                .iter_mut()
                .find(|family| family.layout == entry.id.layout())
            {
                family.entries.push(entry);
            } else {
                families.push(KeyboardLayoutFamily {
                    layout: entry.id.layout().to_owned(),
                    entries: vec![entry],
                });
            }
        }
        families
    }

    /// Returns the number of pages for a given page size.
    pub fn page_count(&self, page_size: usize) -> usize {
        if page_size == 0 {
            return 1;
        }
        self.available.len().div_ceil(page_size).max(1)
    }

    /// Returns the catalogue slice for the requested page.
    pub fn page_items(&self, page: usize, page_size: usize) -> Vec<KeyboardLayoutInfo> {
        if page_size == 0 {
            return Vec::new();
        }
        let start = page.min(self.page_count(page_size) - 1) * page_size;
        self.available
            .iter()
            .skip(start)
            .take(page_size)
            .cloned()
            .collect()
    }
}

/// Confidence assigned to a non-binding software layout detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyboardLayoutDetectionConfidence {
    Low,
    Medium,
    High,
}

/// A layout candidate detected for one physical keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardLayoutDetection {
    pub device: super::super::InputDeviceId,
    pub suggestion: KeyboardLayoutSuggestion,
    pub confidence: KeyboardLayoutDetectionConfidence,
}

/// Resolves likely keyboard layouts from trusted metadata and optional extensions.
///
/// Implementations must return suggestions only: applying a detected layout
/// always requires an explicit user selection. Raw keystrokes must not be
/// collected or retained for layout detection.
pub trait KeyboardLayoutDetector: Send + Sync {
    fn detect(
        &self,
        device: &super::super::InputDeviceDescriptor,
        system_locale: Option<&str>,
    ) -> Vec<KeyboardLayoutDetection>;
}

/// Physical key position requested by the keyboard identification assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardIdentificationPosition {
    /// Ask for the key immediately to the right of the left Shift key.
    RightOfLeftShift,
}

/// A prompt shown by the identification assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardIdentificationPrompt {
    pub device: DeviceInstanceId,
    pub position: KeyboardIdentificationPosition,
}

/// Physical keyboard geometry inferred from a discriminating key observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardGeometry {
    Ansi,
    Iso,
    Jis,
    Unknown,
}

/// A connected physical keyboard and its confirmed geometry, if known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalKeyboardInfo {
    pub device: super::super::InputDeviceId,
    pub name: String,
    pub geometry: Option<KeyboardGeometry>,
}

/// One neutral physical-key observation used by the geometry assistant.
///
/// Unknown physical identities remain `None`; native key codes must be
/// translated by the platform adapter before entering this contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardKeyObservation {
    pub position: KeyboardIdentificationPosition,
    pub physical_key: Option<PhysicalKeyIdentity>,
}

/// Platform adapter that classifies a transient physical-key observation.
pub trait KeyboardGeometryDetector: Send + Sync {
    fn detect_geometry(&self, observation: KeyboardKeyObservation) -> KeyboardGeometry;
}

/// Outcome of a guided identification attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardIdentificationOutcome {
    GeometryDetected(KeyboardGeometry),
    NeedsManualSelection,
    Cancelled,
}

/// State exposed to the desktop while the identification assistant is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardIdentificationState {
    Idle,
    AwaitingKey(KeyboardIdentificationPrompt),
    Completed(KeyboardIdentificationOutcome),
}

/// Failure while resolving or applying a keyboard layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardLayoutError {
    Unavailable,
    InvalidConfiguration,
    BackendFailure,
}

/// Backend contract for listing, observing and changing software-managed layouts.
pub trait KeyboardLayoutManager: Send + Sync {
    fn available_layouts(&self) -> Vec<KeyboardLayoutInfo>;
    fn suggested_layouts(&self, system_locale: Option<&str>) -> Vec<KeyboardLayoutSuggestion>;
    fn active_selection(&self) -> KeyboardLayoutSelection;
    /// Returns layout requests that have not yet received compositor acknowledgement.
    fn pending_layouts(&self) -> Vec<KeyboardLayoutId>;
    /// Queues a change without changing the active selection until acknowledged.
    fn select_layout(&self, layout: KeyboardLayoutId) -> Result<(), KeyboardLayoutError>;
    fn subscribe(&self) -> Receiver<KeyboardLayoutChange>;
    /// Completes a queued change after compositor application.
    fn complete_layout_change(
        &self,
        request_id: u64,
        result: Result<(), KeyboardLayoutError>,
    ) -> Result<(), KeyboardLayoutError>;
    /// Subscribes to compositor acknowledgements for Shell persistence.
    fn subscribe_results(&self) -> Receiver<KeyboardLayoutApplyResult>;
}

#[cfg(test)]
#[path = "../../../tests/unit/input/keyboard/layout_tests.rs"]
mod tests;
