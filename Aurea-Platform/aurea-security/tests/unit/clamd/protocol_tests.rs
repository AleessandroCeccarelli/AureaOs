// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-security/src/clamd/protocol.rs.
use super::*;
    use aurea_desktop_api::security::{ScanIncompleteReason, ScanVerdict};

    #[test]
    fn parses_clean_replies() {
        assert_eq!(parse_scan_reply(b"stream: OK"), Ok(ScanVerdict::Clean));
        assert_eq!(parse_scan_reply(b"OK"), Ok(ScanVerdict::Clean));
    }

    #[test]
    fn parses_fedora_eicar_signature_reply() {
        assert_eq!(
            parse_scan_reply(b"stream: Eicar-Test-Signature FOUND"),
            Ok(ScanVerdict::ThreatDetected {
                signature_id: ScanSignatureId::new("Eicar-Test-Signature").unwrap()
            })
        );
    }

    #[test]
    fn maps_engine_errors_to_incomplete() {
        assert_eq!(
            parse_scan_reply(b"stream: ERROR"),
            Ok(ScanVerdict::Incomplete {
                reason: ScanIncompleteReason::EngineError
            })
        );
    }

    #[test]
    fn rejects_invalid_and_untrusted_replies() {
        assert_eq!(parse_scan_reply(b""), Err(ClamdProtocolError::EmptyReply));
        assert_eq!(
            parse_scan_reply(&[0xff]),
            Err(ClamdProtocolError::InvalidUtf8)
        );
        assert_eq!(
            parse_scan_reply(b"stream: invalid signature! FOUND"),
            Err(ClamdProtocolError::InvalidSignatureIdentifier)
        );
        assert_eq!(
            parse_scan_reply(b"unrecognized response"),
            Err(ClamdProtocolError::UnexpectedReply)
        );
    }
