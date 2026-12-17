// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public clipboard identities, offers, history metadata and application contracts.

use super::{
    ClipboardError, ClipboardReadStream, ClipboardWriteOffer, ClipboardWriteSource,
    MAX_CLIPBOARD_MIME_TYPE_BYTES, MAX_CLIPBOARD_MIME_TYPES,
};

/// Opaque generation-aware identity for the current clipboard offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClipboardOfferId(u64);

impl ClipboardOfferId {
    /// Creates an identifier assigned by the trusted clipboard provider.
    pub fn from_provider(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

fn is_mime_token(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    33 | 35 | 36 | 37 | 38 | 39 | 42 | 43 | 45 | 46 | 94 | 95 | 96 | 124 | 126
                )
        })
}

fn is_mime_parameter_value(value: &str) -> bool {
    if is_mime_token(value) {
        return true;
    }

    value.starts_with('"')
        && value.ends_with('"')
        && value.len() >= 2
        && value.as_bytes()[1..value.len() - 1]
            .iter()
            .all(|byte| (0x20..=0x7e).contains(byte) && *byte != 34 && *byte != 92)
}

/// Validated MIME type or legacy Wayland selection atom offered by a source.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClipboardMimeType(String);

impl ClipboardMimeType {
    pub fn new(value: impl Into<String>) -> Result<Self, ClipboardError> {
        let value = value.into();
        let mut segments = value.split(';');
        let media_type = segments.next().unwrap_or_default();
        let valid_media_type = if let Some((kind, subtype)) = media_type.split_once('/') {
            !subtype.contains('/') && is_mime_token(kind) && is_mime_token(subtype)
        } else {
            // Wayland also carries legacy selection atoms such as UTF8_STRING,
            // STRING and TEXT. Preserve them as opaque, validated identifiers.
            is_mime_token(media_type)
        };
        let valid_parameters = segments.all(|parameter| {
            let Some((name, value)) = parameter.split_once('=') else {
                return false;
            };
            is_mime_token(name) && is_mime_parameter_value(value)
        });
        if value.is_empty()
            || value.len() > MAX_CLIPBOARD_MIME_TYPE_BYTES
            // Control characters are never valid, but spaces are permitted
            // inside quoted MIME parameter values (for example, name="Aurea OS").
            || value.bytes().any(|byte| byte.is_ascii_control())
            || !valid_media_type
            || !valid_parameters
        {
            return Err(ClipboardError::InvalidMimeType);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether this representation is one of AureaOS's supported UTF-8 text
    /// formats. MIME media types and charset values are case-insensitive;
    /// arbitrary text subtypes and non-UTF-8 charsets are not accepted.
    pub fn is_supported_utf8_text(&self) -> bool {
        let mut segments = self.0.split(';');
        let media_type = segments.next().unwrap_or_default().trim();
        if media_type.eq_ignore_ascii_case("UTF8_STRING")
            || media_type.eq_ignore_ascii_case("TEXT")
        {
            return segments.next().is_none();
        }
        if !media_type.eq_ignore_ascii_case("text/plain") {
            return false;
        }

        segments.all(|parameter| {
            let Some((name, value)) = parameter.split_once('=') else {
                return false;
            };
            name.trim().eq_ignore_ascii_case("charset")
                && value.trim().trim_matches('"').eq_ignore_ascii_case("utf-8")
        })
    }
}

/// Opaque identity assigned by the trusted clipboard broker to one Wayland client.
///
/// IDs are session-scoped and become invalid when the client disconnects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClipboardClientId(u64);

impl ClipboardClientId {
    /// Creates an identity inside the trusted provider/broker boundary.
    pub fn from_provider(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

/// Lifecycle and permission changes for registered clipboard clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardClientEvent {
    Connected {
        client: ClipboardClientId,
    },
    Disconnected {
        client: ClipboardClientId,
    },
    PermissionsChanged {
        client: ClipboardClientId,
        read: ClipboardPermission,
        write: ClipboardPermission,
    },
}

/// Coalescible notification that the authoritative selection changed.
///
/// The revision is a wake-up/freshness hint only: consumers must call
/// `ClipboardProvider::snapshot` on receipt instead of trusting queued metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardSelectionEvent {
    pub revision: u64,
}

/// Current clipboard permission state for one operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipboardPermission {
    /// The provider may perform the requested operation.
    Granted,
    /// User consent is required before access can proceed.
    PromptRequired,
    /// Access was explicitly denied or revoked.
    Denied,
    /// No clipboard provider is currently available.
    #[default]
    Unavailable,
}

/// Public metadata for the active clipboard selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardOffer {
    id: ClipboardOfferId,
    mime_types: Vec<ClipboardMimeType>,
}

impl ClipboardOffer {
    pub fn new(
        id: ClipboardOfferId,
        mime_types: Vec<ClipboardMimeType>,
    ) -> Result<Self, ClipboardError> {
        validate_mime_types(&mime_types)?;
        Ok(Self { id, mime_types })
    }

    pub fn id(&self) -> ClipboardOfferId {
        self.id
    }

    pub fn mime_types(&self) -> &[ClipboardMimeType] {
        &self.mime_types
    }

    pub fn supports(&self, mime_type: &ClipboardMimeType) -> bool {
        self.mime_types.contains(mime_type)
    }
}

/// Read-only session snapshot; it contains metadata, never clipboard payload bytes.
/// Per-client grants are queried separately through `ClipboardProvider::client_permissions`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClipboardSnapshot {
    pub offer: Option<ClipboardOffer>,
    /// Registered Wayland owner when the selection originated from a native
    /// Wayland client. `None` identifies a provider/application-owned offer.
    ///
    /// Compositor bridges must use this field to avoid echoing native Wayland
    /// selections back into Smithay as compositor-owned selections.
    pub owner: Option<ClipboardClientId>,
    pub read_permission: ClipboardPermission,
    pub write_permission: ClipboardPermission,
}

/// Stable identity for one retained clipboard-history item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClipboardHistoryEntryId(u64);

impl ClipboardHistoryEntryId {
    /// Creates an ID assigned by the trusted history service.
    pub fn from_service(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

/// Content classification used to decide whether an offer may enter history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipboardContentClassification {
    /// Ordinary user content; still subject to size and MIME policy.
    #[default]
    General,
    /// Sensitive content that must never be retained in history.
    Sensitive,
    /// One-time content that must be discarded after the current selection.
    Ephemeral,
}

/// User-configurable history policy. The service must clamp values to its
/// platform safety limits and must never persist Sensitive or Ephemeral items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardHistoryPolicy {
    pub enabled: bool,
    pub persist_across_restarts: bool,
    pub maximum_entries: u16,
    pub maximum_entry_bytes: u64,
    pub retention_seconds: u64,
}

impl Default for ClipboardHistoryPolicy {
    fn default() -> Self {
        Self {
            // History is opt-in. The Shell settings surface can enable it after
            // the user has made an explicit choice.
            enabled: false,
            persist_across_restarts: false,
            maximum_entries: 100,
            maximum_entry_bytes: 16 * 1024 * 1024,
            retention_seconds: 7 * 24 * 60 * 60,
        }
    }
}

/// Metadata returned to authorized history clients. Payload bytes and native
/// source handles are deliberately excluded from list results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardHistoryEntry {
    pub id: ClipboardHistoryEntryId,
    pub created_at_unix_millis: u64,
    pub mime_types: Vec<ClipboardMimeType>,
    pub content_bytes: u64,
    pub text_preview: Option<String>,
}

/// Bounded pagination request for clipboard history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipboardHistoryQuery {
    pub before: Option<ClipboardHistoryEntryId>,
    pub limit: u16,
}

/// Application-facing clipboard contract. Implementations must authorize each
/// operation against the caller's application identity and declared capability.
/// This interface is distinct from the trusted in-process ClipboardProvider.
pub trait ApplicationClipboard: Send + Sync {
    /// Publishes a MIME-typed offer through the system permission broker.
    /// The caller retains no authority over the provider after publication.
    fn write(
        &self,
        offer: ClipboardWriteOffer,
        source: std::sync::Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError>;

    /// Returns metadata for the current selection without exposing payload bytes.
    fn current(&self) -> Result<Option<ClipboardOffer>, ClipboardError>;

    /// Reads one MIME representation of the current selection.
    fn read_current(
        &self,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError>;

    /// Lists bounded, non-sensitive history metadata.
    fn history(
        &self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError>;

    /// Reads one retained representation after rechecking history permission.
    fn read_history(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError>;

    /// Clears retained history. Does not alter the current clipboard selection.
    fn clear_history(&self) -> Result<(), ClipboardError>;
}

pub(super) fn validate_mime_types(mime_types: &[ClipboardMimeType]) -> Result<(), ClipboardError> {
    if mime_types.is_empty() || mime_types.len() > MAX_CLIPBOARD_MIME_TYPES {
        return Err(ClipboardError::InvalidOffer);
    }
    for (index, mime) in mime_types.iter().enumerate() {
        if mime_types[..index].contains(mime) {
            return Err(ClipboardError::DuplicateMimeType);
        }
    }
    Ok(())
}


#[cfg(test)]
mod mime_text_tests {
    use super::*;

    #[test]
    fn supported_utf8_text_mime_matching_is_case_insensitive() {
        for value in [
            "text/plain",
            "TEXT/PLAIN",
            "text/plain;charset=utf-8",
            "Text/Plain;Charset=UTF-8",
            "text/plain;charset=\"utf-8\"",
            "UTF8_STRING",
            "utf8_string",
            "TEXT",
        ] {
            assert!(
                ClipboardMimeType::new(value)
                    .unwrap()
                    .is_supported_utf8_text(),
                "{value}"
            );
        }
    }

    #[test]
    fn unsupported_text_subtypes_and_non_utf8_charsets_are_rejected() {
        for value in [
            "text/html",
            "text/markdown",
            "text/plain;charset=utf-16",
            "text/plain;format=flowed",
            "image/png",
        ] {
            assert!(
                !ClipboardMimeType::new(value)
                    .unwrap()
                    .is_supported_utf8_text(),
                "{value}"
            );
        }
    }
}
