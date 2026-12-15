// SPDX-License-Identifier: GPL-3.0-or-later
// Test module migrated from Aurea-APIs/aurea-clipboard/src/application.rs.
use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct RevokeOnSecondCheck {
        checks: AtomicUsize,
    }

    impl ClipboardApplicationAuthorizer for RevokeOnSecondCheck {
        fn authorize(&self, _capability: ApplicationCapability) -> Result<(), ClipboardError> {
            if self.checks.fetch_add(1, Ordering::AcqRel) == 0 {
                Ok(())
            } else {
                Err(ClipboardError::PermissionDenied)
            }
        }
    }

    struct CancellationObservedSource {
        cancelled: Arc<AtomicBool>,
    }

    impl ClipboardWriteSource for CancellationObservedSource {
        fn stream(
            &self,
            _mime_type: &ClipboardMimeType,
            sink: ClipboardTransferSender,
        ) -> Result<(), ClipboardError> {
            sink.send_chunk(vec![1])?;
            Ok(())
        }

        fn cancel(&self) {
            self.cancelled.store(true, Ordering::Release);
        }
    }

    #[test]
    fn write_revocation_cancels_the_application_source_mid_transfer() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let original: Arc<dyn ClipboardWriteSource> = Arc::new(CancellationObservedSource {
            cancelled: Arc::clone(&cancelled),
        });
        let guarded = AuthorizedWriteSource {
            source: original,
            authorizer: Arc::new(RevokeOnSecondCheck {
                checks: AtomicUsize::new(0),
            }),
        };
        let mime = ClipboardMimeType::new("text/plain;charset=utf-8").unwrap();
        let (sink, _stream) = clipboard_read_stream();

        assert_eq!(
            guarded.stream(&mime, sink),
            Err(ClipboardError::PermissionDenied)
        );
        assert!(cancelled.load(Ordering::Acquire));
    }
