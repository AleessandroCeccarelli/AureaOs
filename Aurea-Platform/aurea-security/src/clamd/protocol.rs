// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — ClamD wire protocol
// Copyright (C) 2026 Alessandro Ceccarelli

//! Strict framing and reply parsing for the subset of ClamD used by Shield.

use aurea_desktop_api::security::{ScanContractError, ScanSignatureId, ScanVerdict};

pub(super) const FILDES_COMMAND: &[u8] = b"zFILDES\0";
pub(super) const VERSION_COMMANDS_COMMAND: &[u8] = b"zVERSIONCOMMANDS\0";
pub(super) const FILDES_COMMAND_NAME: &str = "FILDES";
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

pub(super) fn supports_fildes(reply: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(reply) else {
        return false;
    };
    text.split_ascii_whitespace()
        .any(|command| command == FILDES_COMMAND_NAME)
}

pub(super) fn parse_scan_reply(reply: &[u8]) -> Result<ScanVerdict, ClamdProtocolError> {
    if reply.is_empty() {
        return Err(ClamdProtocolError::EmptyReply);
    }
    let text = std::str::from_utf8(reply).map_err(|_| ClamdProtocolError::InvalidUtf8)?;
    let text = text.trim();

    if text.ends_with(": OK") || text == "OK" {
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
                ScanContractError::InvalidSignatureId => {
                    ClamdProtocolError::InvalidSignatureIdentifier
                }
                ScanContractError::ZeroIdentifier => ClamdProtocolError::InvalidSignatureIdentifier,
            })?;
        return Ok(ScanVerdict::ThreatDetected { signature_id });
    }

    if text.ends_with(" ERROR") || text == "ERROR" {
        return Ok(ScanVerdict::Incomplete {
            reason: aurea_desktop_api::security::ScanIncompleteReason::EngineError,
        });
    }

    Err(ClamdProtocolError::UnexpectedReply)
}
