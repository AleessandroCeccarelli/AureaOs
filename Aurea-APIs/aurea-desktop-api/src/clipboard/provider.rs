// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Trusted in-process provider and application-owned payload-source contracts.

use super::types::validate_mime_types;
use super::{
    ClipboardClientId, ClipboardContentClassification, ClipboardError, ClipboardMimeType,
    ClipboardOffer, ClipboardOfferId, ClipboardPermission, ClipboardReadStream,
    ClipboardSelectionEvent, ClipboardSnapshot, ClipboardTransferSender,
};
use std::sync::mpsc::{self, Receiver};

/// Trusted in-process provider contract shared by Shell and compositor.
///
/// This is a trusted in-process capability, not an application-facing IPC
/// endpoint. The compositor maps Wayland protocol clients to provider-issued
/// IDs so provider-owned offers can be delivered to the exact requesting
/// protocol client and transfers can be cancelled on disconnect.
///
/// These session-level Wayland grants are not installed-application identity
/// and must not be presented as per-application PermissionBroker decisions.
/// Ordinary application-owned `wl_data_device` transfers remain on the
/// compositor's native Wayland source-to-destination path and do not pass through these grants.
/// The separate AureaOS `ApplicationClipboard` IPC surface must authenticate
/// its caller and apply the PermissionBroker independently before it is
/// exposed to applications. Never expose this trusted provider directly to
/// untrusted processes. An offer ID is a freshness token, not an authorization
/// credential.
pub trait ClipboardProvider: Send + Sync {
    /// Subscribes to coalesced selection changes. The default implementation
    /// returns a closed receiver for providers that do not publish events.
    fn subscribe_selection_events(&self) -> Receiver<ClipboardSelectionEvent> {
        let (_sender, receiver) = mpsc::channel();
        receiver
    }

    /// Registers a Wayland protocol peer for provider-owned offer delivery.
    ///
    /// The resulting session-level read/write grants implement the normal
    /// shared Wayland clipboard semantics for compositor-owned offers. They
    /// are not application identity or per-app PermissionBroker grants.
    fn register_client(&self) -> Result<ClipboardClientId, ClipboardError>;

    /// Revokes all grants and ownership associated with a disconnected client.
    fn unregister_client(&self, client: ClipboardClientId);

    /// Returns one client's current read/write grants.
    fn client_permissions(
        &self,
        client: ClipboardClientId,
    ) -> Result<(ClipboardPermission, ClipboardPermission), ClipboardError>;

    /// Changes one client's read/write grants. Revocation cancels active reads.
    fn set_client_permissions(
        &self,
        client: ClipboardClientId,
        read: ClipboardPermission,
        write: ClipboardPermission,
    ) -> Result<bool, ClipboardError>;

    /// Returns whether this client may receive the current clipboard selection.
    fn client_can_read(&self, client: ClipboardClientId) -> bool;

    /// Publishes a provider offer associated with one registered Wayland peer.
    ///
    /// This associates a provider-created offer with a registered protocol peer.
    /// It does not mirror native Wayland selections or authenticate the installed
    /// application behind the peer. Native application selections remain owned
    /// exclusively by the compositor's Wayland protocol implementation and never enter this provider.
    fn write_for(
        &self,
        client: ClipboardClientId,
        offer: ClipboardWriteOffer,
        source: std::sync::Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError>;

    fn snapshot(&self) -> ClipboardSnapshot;

    /// Whether clipboard history currently keeps captured selections. The
    /// compositor reads a native selection for history only when this is true.
    fn history_capture_enabled(&self) -> bool {
        false
    }

    /// Queues the text of a native Wayland selection as a history copy. It
    /// never replaces or republishes the live selection.
    fn record_native_text(&self, _text: &str) -> Result<(), ClipboardError> {
        Err(ClipboardError::ProviderUnavailable)
    }

    /// Starts an asynchronous read for a trusted in-process caller.
    fn read(
        &self,
        offer: ClipboardOfferId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError>;

    /// Starts an asynchronous read of a provider-owned offer for one registered
    /// Wayland protocol peer. This is separate from native app-to-app paste.
    fn read_for(
        &self,
        client: ClipboardClientId,
        offer: ClipboardOfferId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError>;

    /// Returns the current offer only when it is still owned by this client.
    ///
    /// Ownership and metadata are read under one provider state lock so protocol
    /// adapters cannot pair a stale native source with a newer application's offer.
    fn owned_offer(
        &self,
        client: ClipboardClientId,
    ) -> Result<Option<ClipboardOffer>, ClipboardError>;

    /// Replaces the active selection with a new MIME offer.
    ///
    /// The provider becomes responsible for serving its representations and
    /// for releasing the source when it is superseded, cleared or revoked.
    fn write(
        &self,
        offer: ClipboardWriteOffer,
        source: std::sync::Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError>;

    fn clear(&self) -> Result<(), ClipboardError>;
}

/// Application-owned source for one clipboard offer.
///
/// The provider invokes this callback on a worker when a client requests one
/// of the advertised MIME representations. Implementations must stream bounded
/// chunks, must not retain a UI-thread borrow, and must check
/// `ClipboardTransferSender::is_cancelled` during long-running operations.
pub trait ClipboardWriteSource: Send + Sync {
    /// Streams payload chunks for the requested representation.
    ///
    /// The provider owns transfer completion and failure signaling. Sources
    /// must send data chunks only; the provider emits exactly one terminal
    /// event after this method returns.
    fn stream(
        &self,
        mime_type: &ClipboardMimeType,
        sink: ClipboardTransferSender,
    ) -> Result<(), ClipboardError>;

    /// Stops producing data when this offer is replaced or cleared.
    ///
    /// Implementations should make cancellation prompt and idempotent.
    /// The default is suitable for immutable, self-contained sources.
    fn cancel(&self) {}

    /// Creates an immutable, independently valid source lease for history
    /// capture. Returning None opts out of history capture. Implementations
    /// must never return the live selection object when its lifetime is tied
    /// to a Wayland source that can be cancelled by a later selection.
    ///
    /// The returned source must remain readable after the live offer is
    /// replaced or cleared, and its payload must be bounded by the advertised
    /// MIME/transfer limits. This hook is called synchronously and must be
    /// cheap: clone an immutable buffer or a stable snapshot handle only.
    fn history_snapshot(&self) -> Option<std::sync::Arc<dyn ClipboardWriteSource>> {
        None
    }

    /// Returns whether the source can still serve representations.
    ///
    /// The default is appropriate for self-contained immutable sources.
    /// Protocol adapters should return false after their owning client exits
    /// or the native selection is cancelled.
    fn is_valid(&self) -> bool {
        true
    }
}

/// A new clipboard selection supplied by an authorized application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardWriteOffer {
    mime_types: Vec<ClipboardMimeType>,
    classification: ClipboardContentClassification,
}

impl ClipboardWriteOffer {
    /// Creates an offer with conservative sensitivity by default. Sources
    /// must opt into General explicitly after applying their own data policy.
    pub fn new(mime_types: Vec<ClipboardMimeType>) -> Result<Self, ClipboardError> {
        Self::new_classified(mime_types, ClipboardContentClassification::Sensitive)
    }

    /// Creates an offer with an explicit sensitivity classification.
    pub fn new_classified(
        mime_types: Vec<ClipboardMimeType>,
        classification: ClipboardContentClassification,
    ) -> Result<Self, ClipboardError> {
        validate_mime_types(&mime_types)?;
        Ok(Self {
            mime_types,
            classification,
        })
    }

    pub fn mime_types(&self) -> &[ClipboardMimeType] {
        &self.mime_types
    }

    pub fn classification(&self) -> ClipboardContentClassification {
        self.classification
    }
}
