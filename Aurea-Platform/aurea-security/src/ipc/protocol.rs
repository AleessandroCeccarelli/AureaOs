// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield broker wire protocol
// Copyright (C) 2026 Alessandro Ceccarelli

//! Versioned, bounded framing for the private local Shield broker socket.
//!
//! The protocol intentionally carries opaque object handles, never paths,
//! caller-supplied identities, budgets or ClamAV command strings.

use aurea_desktop_api::security::{ScanObjectHandle, ScanTrigger, ScanWorkClass};

pub const BROKER_PROTOCOL_VERSION: u8 = 1;
pub const BROKER_HEADER_BYTES: usize = 8;
pub const BROKER_MAX_PAYLOAD_BYTES: usize = 64;
const BROKER_MAGIC: &[u8; 4] = b"AUSH";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BrokerOperation {
    RegisterObject = 1,
    ScanObject = 2,
    RevokeObject = 3,
}

impl TryFrom<u8> for BrokerOperation {
    type Error = BrokerProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::RegisterObject),
            2 => Ok(Self::ScanObject),
            3 => Ok(Self::RevokeObject),
            _ => Err(BrokerProtocolError::UnknownOperation),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrokerFrame<'a> {
    pub operation: BrokerOperation,
    pub payload: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanObjectCommand {
    pub object: ScanObjectHandle,
    pub trigger: ScanTrigger,
    pub work_class: ScanWorkClass,
}

impl ScanObjectCommand {
    pub const ENCODED_BYTES: usize = 18;

    pub fn decode(payload: &[u8]) -> Result<Self, BrokerProtocolError> {
        if payload.len() != Self::ENCODED_BYTES {
            return Err(BrokerProtocolError::InvalidPayloadLength);
        }
        let object_bytes: [u8; 16] = payload[..16]
            .try_into()
            .map_err(|_| BrokerProtocolError::InvalidPayloadLength)?;
        let object = ScanObjectHandle::new(object_bytes)
            .map_err(|_| BrokerProtocolError::InvalidIdentifier)?;
        let trigger = match payload[16] {
            1 => ScanTrigger::FirstExecution,
            2 => ScanTrigger::ExecutableChanged,
            3 => ScanTrigger::DownloadCompleted,
            4 => ScanTrigger::PackageInstalled,
            5 => ScanTrigger::ExplicitUserRequest,
            6 => ScanTrigger::IntelligenceGenerationChanged,
            _ => return Err(BrokerProtocolError::InvalidEnumValue),
        };
        let work_class = match payload[17] {
            1 => ScanWorkClass::PreExecution,
            2 => ScanWorkClass::OnDemand,
            3 => ScanWorkClass::BackgroundRevalidation,
            _ => return Err(BrokerProtocolError::InvalidEnumValue),
        };
        Ok(Self {
            object,
            trigger,
            work_class,
        })
    }

    pub fn encode(self) -> [u8; Self::ENCODED_BYTES] {
        let mut payload = [0_u8; Self::ENCODED_BYTES];
        payload[..16].copy_from_slice(self.object.as_bytes());
        payload[16] = match self.trigger {
            ScanTrigger::FirstExecution => 1,
            ScanTrigger::ExecutableChanged => 2,
            ScanTrigger::DownloadCompleted => 3,
            ScanTrigger::PackageInstalled => 4,
            ScanTrigger::ExplicitUserRequest => 5,
            ScanTrigger::IntelligenceGenerationChanged => 6,
        };
        payload[17] = match self.work_class {
            ScanWorkClass::PreExecution => 1,
            ScanWorkClass::OnDemand => 2,
            ScanWorkClass::BackgroundRevalidation => 3,
        };
        payload
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrokerProtocolError {
    InvalidMagic,
    UnsupportedVersion,
    UnknownOperation,
    PayloadTooLarge,
    InvalidPayloadLength,
    InvalidIdentifier,
    InvalidEnumValue,
}

pub fn decode_header(
    header: &[u8; BROKER_HEADER_BYTES],
) -> Result<(BrokerOperation, usize), BrokerProtocolError> {
    if &header[..4] != BROKER_MAGIC {
        return Err(BrokerProtocolError::InvalidMagic);
    }
    if header[4] != BROKER_PROTOCOL_VERSION {
        return Err(BrokerProtocolError::UnsupportedVersion);
    }
    let operation = BrokerOperation::try_from(header[5])?;
    let payload_len = u16::from_be_bytes([header[6], header[7]]) as usize;
    if payload_len > BROKER_MAX_PAYLOAD_BYTES {
        return Err(BrokerProtocolError::PayloadTooLarge);
    }
    Ok((operation, payload_len))
}

pub fn encode_header(
    operation: BrokerOperation,
    payload_len: usize,
) -> Result<[u8; BROKER_HEADER_BYTES], BrokerProtocolError> {
    if payload_len > BROKER_MAX_PAYLOAD_BYTES || payload_len > u16::MAX as usize {
        return Err(BrokerProtocolError::PayloadTooLarge);
    }
    let mut header = [0_u8; BROKER_HEADER_BYTES];
    header[..4].copy_from_slice(BROKER_MAGIC);
    header[4] = BROKER_PROTOCOL_VERSION;
    header[5] = operation as u8;
    header[6..8].copy_from_slice(&(payload_len as u16).to_be_bytes());
    Ok(header)
}

pub fn encode_handle_response(handle: ScanObjectHandle) -> [u8; 16] {
    *handle.as_bytes()
}

pub fn decode_handle_payload(payload: &[u8]) -> Result<ScanObjectHandle, BrokerProtocolError> {
    let bytes: [u8; 16] = payload
        .try_into()
        .map_err(|_| BrokerProtocolError::InvalidPayloadLength)?;
    ScanObjectHandle::new(bytes).map_err(|_| BrokerProtocolError::InvalidIdentifier)
}
