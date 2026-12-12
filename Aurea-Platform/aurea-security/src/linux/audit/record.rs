// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit record framing
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded parser for Netlink datagrams carrying Linux Audit records.
//!
//! Raw payloads are intentionally preserved. One audit event can contain
//! multiple record types and must be correlated before normalization.

/// Maximum accepted Netlink datagram size (64 KiB).
pub const MAX_AUDIT_DATAGRAM_BYTES: usize = 64 * 1024;
const NETLINK_HEADER_BYTES: usize = 16;
const NETLINK_ALIGNTO: usize = 4;

/// One framed Netlink message containing an Audit record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditNetlinkMessage {
    message_type: u16,
    flags: u16,
    sequence: u32,
    port_id: u32,
    payload: Vec<u8>,
}

impl AuditNetlinkMessage {
    pub fn message_type(&self) -> u16 {
        self.message_type
    }
    pub fn flags(&self) -> u16 {
        self.flags
    }
    pub fn sequence(&self) -> u32 {
        self.sequence
    }
    pub fn port_id(&self) -> u32 {
        self.port_id
    }
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
}

/// Framing or validation failure for an Audit Netlink datagram.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditRecordError {
    EmptyDatagram,
    DatagramTooLarge,
    TruncatedHeader,
    InvalidMessageLength,
    TruncatedMessage,
    InvalidAlignment,
}

impl std::fmt::Display for AuditRecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid Linux Audit Netlink datagram: {self:?}")
    }
}

impl std::error::Error for AuditRecordError {}

/// Parse every Netlink frame in one datagram without interpreting audit text.
pub fn parse_audit_datagram(datagram: &[u8]) -> Result<Vec<AuditNetlinkMessage>, AuditRecordError> {
    if datagram.is_empty() {
        return Err(AuditRecordError::EmptyDatagram);
    }
    if datagram.len() > MAX_AUDIT_DATAGRAM_BYTES {
        return Err(AuditRecordError::DatagramTooLarge);
    }

    let mut messages = Vec::new();
    let mut offset = 0usize;

    while offset < datagram.len() {
        let remaining = datagram.len() - offset;
        if remaining < NETLINK_HEADER_BYTES {
            return Err(AuditRecordError::TruncatedHeader);
        }

        let header = &datagram[offset..offset + NETLINK_HEADER_BYTES];
        let length = u32::from_ne_bytes(header[0..4].try_into().expect("fixed header")) as usize;
        let message_type = u16::from_ne_bytes(header[4..6].try_into().expect("fixed header"));
        let flags = u16::from_ne_bytes(header[6..8].try_into().expect("fixed header"));
        let sequence = u32::from_ne_bytes(header[8..12].try_into().expect("fixed header"));
        let port_id = u32::from_ne_bytes(header[12..16].try_into().expect("fixed header"));

        if length < NETLINK_HEADER_BYTES {
            return Err(AuditRecordError::InvalidMessageLength);
        }
        if length > remaining {
            return Err(AuditRecordError::TruncatedMessage);
        }

        messages.push(AuditNetlinkMessage {
            message_type,
            flags,
            sequence,
            port_id,
            payload: datagram[offset + NETLINK_HEADER_BYTES..offset + length].to_vec(),
        });

        let aligned = length
            .checked_add(NETLINK_ALIGNTO - 1)
            .ok_or(AuditRecordError::InvalidAlignment)?
            & !(NETLINK_ALIGNTO - 1);
        if aligned > remaining {
            if length == remaining {
                offset = datagram.len();
            } else {
                return Err(AuditRecordError::InvalidAlignment);
            }
        } else {
            offset += aligned;
        }
    }

    Ok(messages)
}
