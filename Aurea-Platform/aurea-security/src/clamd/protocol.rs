// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — ClamD wire protocol
// Copyright (C) 2026 Alessandro Ceccarelli

//! Strict framing and reply parsing for the subset of ClamD used by Shield.

use aurea_desktop_api::security::{ScanContractError, ScanSignatureId, ScanVerdict};

pub(super) const INSTREAM_COMMAND: &[u8] = b"zINSTREAM\0";
pub(super) const MAX_REPLY_BYTES: usize = 4096;

/// Failure while parsing a daemon reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClamdProtocolError {
    EmptyReply,
    MissingTerminator,
    ReplyTooLarge,
    InvalidUtf8,
    UnexpectedReply,
    InvalidSignatureIdentifier,
}

pub(super) fn parse_scan_reply(reply: &[u8]) -> Result<ScanVerdict, ClamdProtocolError> {
    if reply.is_empty() {
        return Err(ClamdProtocolError::EmptyReply);
    }
    let text = std::str::from_utf8(reply)
        .map_err(|_| ClamdProtocolError::InvalidUtf8)?
        .trim();
    if text == "OK" || text.ends_with(": OK") {
        return Ok(ScanVerdict::Clean);
    }
    if let Some(prefix) = text.strip_suffix(" FOUND") {
        let signature = prefix
            .rsplit_once(": ")
            .map(|(_, signature)| signature)
            .unwrap_or(prefix)
            .trim();
        let signature_id =
            ScanSignatureId::new(signature.to_owned()).map_err(|error| match error {
                ScanContractError::InvalidSignatureId | ScanContractError::ZeroIdentifier => {
                    ClamdProtocolError::InvalidSignatureIdentifier
                }
            })?;
        return Ok(ScanVerdict::ThreatDetected { signature_id });
    }
    if text == "ERROR" || text.ends_with(" ERROR") {
        return Ok(ScanVerdict::Incomplete {
            reason: aurea_desktop_api::security::ScanIncompleteReason::EngineError,
        });
    }
    Err(ClamdProtocolError::UnexpectedReply)
}

#[cfg(test)]
mod tests {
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
}
