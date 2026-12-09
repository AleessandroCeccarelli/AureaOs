// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard Service
// Copyright (C) 2026 Alessandro Ceccarelli

//! In-process clipboard provider core.
//!
//! This crate owns the active offer and its source lifetime. Native Wayland
//! selection ownership and caller authentication are platform-adapter duties;
//! this service deliberately does not pretend to implement those boundaries.

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};
use std::thread;

use aurea_desktop_api::clipboard::{
    ClipboardError, ClipboardMimeType, ClipboardOffer, ClipboardOfferId,
    ClipboardPermission, ClipboardProvider, ClipboardReadStream, ClipboardSnapshot,
    ClipboardTransferSender, ClipboardWriteOffer, ClipboardWriteSource,
    clipboard_read_stream,
};

/// Maximum concurrent clipboard reads serviced by worker threads.
pub const MAX_ACTIVE_CLIPBOARD_TRANSFERS: usize = 8;

struct TransferPermit(Arc<AtomicUsize>);

impl Drop for TransferPermit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

struct ActiveOffer {
    id: ClipboardOfferId,
    metadata: ClipboardOffer,
    source: Arc<dyn ClipboardWriteSource>,
}

#[derive(Default)]
struct State {
    active: Option<ActiveOffer>,
    read_permission: ClipboardPermission,
    write_permission: ClipboardPermission,
}

/// Authoritative in-process clipboard state for one logged-in desktop session.
///
/// The provider never stores payload bytes: an offer retains a source capable
/// of streaming the requested MIME representation on demand. Replacing or
/// clearing an offer releases the previous source as soon as active transfers
/// finish their own source reference.
pub struct ClipboardService {
    state: RwLock<State>,
    next_offer: AtomicU64,
    active_transfers: Arc<AtomicUsize>,
}

impl Default for ClipboardService {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardService {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(State {
                active: None,
                read_permission: ClipboardPermission::PromptRequired,
                write_permission: ClipboardPermission::Granted,
            }),
            next_offer: AtomicU64::new(1),
            active_transfers: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Updates the trusted session policy and returns whether it changed.
    pub fn set_permissions(
        &self,
        read: ClipboardPermission,
        write: ClipboardPermission,
    ) -> bool {
        let revoked_source = {
            let mut state = self.state.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.read_permission == read && state.write_permission == write {
                return false;
            }
            state.read_permission = read;
            state.write_permission = write;

            // A source must not remain active after its write capability is
            // withdrawn. Read access is independent and does not erase content.
            (write != ClipboardPermission::Granted)
                .then(|| state.active.take())
                .flatten()
        };

        if let Some(source) = revoked_source {
            source.source.cancel();
        }
        true
    }

    fn permission_error(permission: ClipboardPermission) -> Result<(), ClipboardError> {
        match permission {
            ClipboardPermission::Granted => Ok(()),
            ClipboardPermission::PromptRequired => Err(ClipboardError::PermissionRequired),
            ClipboardPermission::Denied => Err(ClipboardError::PermissionDenied),
            ClipboardPermission::Unavailable => Err(ClipboardError::ProviderUnavailable),
        }
    }

    fn next_id(&self) -> ClipboardOfferId {
        let value = self.next_offer.fetch_add(1, Ordering::Relaxed);
        ClipboardOfferId::from_provider(value)
    }
}

impl ClipboardProvider for ClipboardService {
    fn snapshot(&self) -> ClipboardSnapshot {
        let state = self.state.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        ClipboardSnapshot {
            offer: state.active.as_ref().map(|offer| offer.metadata.clone()),
            read_permission: state.read_permission,
            write_permission: state.write_permission,
        }
    }

    fn read(
        &self,
        offer_id: ClipboardOfferId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        let source = {
            let state = self.state.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            Self::permission_error(state.read_permission)?;
            let offer = state.active.as_ref().ok_or(ClipboardError::ProviderUnavailable)?;
            if offer.id != offer_id {
                return Err(ClipboardError::OfferChanged);
            }
            if !offer.metadata.supports(mime_type) {
                return Err(ClipboardError::UnsupportedMimeType);
            }
            Arc::clone(&offer.source)
        };

        self.active_transfers
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |active| {
                (active < MAX_ACTIVE_CLIPBOARD_TRANSFERS).then_some(active + 1)
            })
            .map_err(|_| ClipboardError::TransportFailure)?;

        // Construct the permit before spawning so a thread-creation failure
        // drops it with the unstarted closure and releases the concurrency slot.
        let permit = TransferPermit(Arc::clone(&self.active_transfers));
        let mime_type = mime_type.clone();
        let (sender, stream) = clipboard_read_stream();
        thread::Builder::new()
            .name("aurea-clipboard-read".to_owned())
            .spawn(move || {
                let _permit = permit;
                let failure_sender = sender.clone();
                match source.stream(&mime_type, sender) {
                    Ok(()) => {
                        let _ = failure_sender.finish();
                    }
                    Err(error) => {
                        // Never log payload metadata; still terminate the consumer
                        // stream with an explicit typed failure.
                        let _ = failure_sender.fail(error);
                    }
                }
            })
            .map_err(|_| ClipboardError::TransportFailure)?;
        Ok(stream)
    }

    fn write(
        &self,
        offer: ClipboardWriteOffer,
        source: Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        let previous = {
            let mut state = self.state.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            Self::permission_error(state.write_permission)?;
            let id = self.next_id();
            let metadata = ClipboardOffer::new(id, offer.mime_types().to_vec())?;
            let previous = state.active.replace(ActiveOffer { id, metadata, source });
            (id, previous)
        };

        // Never invoke application-owned callbacks while holding service state.
        if let Some(previous) = previous.1 {
            previous.source.cancel();
        }
        Ok(previous.0)
    }

    fn clear(&self) -> Result<(), ClipboardError> {
        let previous = {
            let mut state = self.state.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            // Clearing is a revocation/cleanup operation, not a new write.
            // It must remain available even after write permission is denied.
            state.active.take()
        };

        // Cancellation may call into an application or protocol adapter.
        // Keep it outside the lock to avoid re-entrant deadlocks.
        if let Some(previous) = previous {
            previous.source.cancel();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use aurea_desktop_api::clipboard::{ClipboardTransferEvent, MAX_CLIPBOARD_CHUNK_BYTES};

    struct BytesSource(Vec<u8>);

    impl ClipboardWriteSource for BytesSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            for chunk in self.0.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
                sink.send_chunk(chunk.to_vec())?;
            }
            Ok(())
        }
    }

    fn offer() -> ClipboardWriteOffer {
        ClipboardWriteOffer::new(vec![ClipboardMimeType::new("text/plain;charset=utf-8").unwrap()])
            .unwrap()
    }

    #[test]
    fn writes_offer_and_reads_its_payload_asynchronously() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service.write(offer(), Arc::new(BytesSource("AureaOS".as_bytes().to_vec()))).unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();
        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Chunk(b"AureaOS".to_vec())
        );
        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Finished
        );
    }

    #[test]
    fn large_payload_is_streamed_in_bounded_chunks_without_truncation() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let payload = vec![0x5a; MAX_CLIPBOARD_CHUNK_BYTES * 20 + 17];
        let expected_len = payload.len();
        let id = service.write(offer(), Arc::new(BytesSource(payload))).unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();

        let mut received = 0;
        loop {
            match stream.recv_timeout(Duration::from_secs(2)).unwrap() {
                ClipboardTransferEvent::Chunk(chunk) => {
                    assert!(!chunk.is_empty());
                    assert!(chunk.len() <= MAX_CLIPBOARD_CHUNK_BYTES);
                    received += chunk.len();
                }
                ClipboardTransferEvent::Finished => break,
                ClipboardTransferEvent::Failed(error) => panic!("transfer failed: {error:?}"),
            }
        }
        assert_eq!(received, expected_len);
    }

    struct FailingSource;

    impl ClipboardWriteSource for FailingSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            _sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            Err(ClipboardError::TransportFailure)
        }
    }

    #[test]
    fn source_failure_is_delivered_as_a_terminal_transfer_event() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service.write(offer(), Arc::new(FailingSource)).unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let stream = service.read(id, &mime).unwrap();

        assert_eq!(
            stream.recv_timeout(Duration::from_secs(1)).unwrap(),
            ClipboardTransferEvent::Failed(ClipboardError::TransportFailure)
        );
    }

    #[test]
    fn stale_offer_and_unsupported_mime_are_rejected() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let id = service.write(offer(), Arc::new(BytesSource(vec![1]))).unwrap();
        let mime = ClipboardMimeType::new("text/plain").unwrap();
        assert!(matches!(service.read(ClipboardOfferId::from_provider(id.value() + 1), &mime), Err(ClipboardError::OfferChanged)));
        assert!(matches!(service.read(id, &mime), Err(ClipboardError::UnsupportedMimeType)));
    }

    #[test]
    fn read_permission_is_enforced_and_revocation_takes_effect() {
        let service = ClipboardService::new();
        let id = service.write(offer(), Arc::new(BytesSource(vec![1]))).unwrap();
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        assert!(matches!(service.read(id, &mime), Err(ClipboardError::PermissionRequired)));
        service.set_permissions(ClipboardPermission::Denied, ClipboardPermission::Granted);
        assert!(matches!(service.read(id, &mime), Err(ClipboardError::PermissionDenied)));
    }

    struct CancelTrackingSource(Arc<AtomicUsize>);

    impl ClipboardWriteSource for CancelTrackingSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            _sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            Ok(())
        }

        fn cancel(&self) {
            self.0.fetch_add(1, Ordering::AcqRel);
        }
    }

    #[test]
    fn revoking_write_permission_clears_the_owned_source() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let cancellations = Arc::new(AtomicUsize::new(0));
        service
            .write(offer(), Arc::new(CancelTrackingSource(Arc::clone(&cancellations))))
            .unwrap();

        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Denied);

        assert!(service.snapshot().offer.is_none());
        assert_eq!(cancellations.load(Ordering::Acquire), 1);
    }

    #[test]
    fn replaced_and_cleared_sources_are_cancelled_once() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let first_cancellations = Arc::new(AtomicUsize::new(0));
        let second_cancellations = Arc::new(AtomicUsize::new(0));

        service
            .write(offer(), Arc::new(CancelTrackingSource(Arc::clone(&first_cancellations))))
            .unwrap();
        service
            .write(offer(), Arc::new(CancelTrackingSource(Arc::clone(&second_cancellations))))
            .unwrap();

        assert_eq!(first_cancellations.load(Ordering::Acquire), 1);
        assert_eq!(second_cancellations.load(Ordering::Acquire), 0);

        service.clear().unwrap();
        assert_eq!(second_cancellations.load(Ordering::Acquire), 1);
    }

    #[test]
    fn replacing_and_clearing_offer_updates_the_single_authoritative_snapshot() {
        let service = ClipboardService::new();
        service.set_permissions(ClipboardPermission::Granted, ClipboardPermission::Granted);
        let first = service.write(offer(), Arc::new(BytesSource(vec![1]))).unwrap();
        let second = service.write(offer(), Arc::new(BytesSource(vec![2]))).unwrap();
        assert_ne!(first, second);
        assert_eq!(service.snapshot().offer.unwrap().id(), second);
        service.clear().unwrap();
        assert!(service.snapshot().offer.is_none());
    }
}
