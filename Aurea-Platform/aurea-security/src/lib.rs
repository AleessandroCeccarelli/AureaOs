// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Security implementation
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private implementation adapters for Aurea Security.
//!
//! This crate is not an application SDK. It implements the contracts from
//! aurea-desktop-api and is intended to be consumed only by trusted
//! AureaOS services. It deliberately contains no persistent key provider:
//! key material must be supplied by a separately reviewed platform adapter.

mod aead;
mod clamd;
mod linux;

pub use aead::{KeyMaterialProvider, XChaCha20Poly1305Provider};
pub use linux::{LinuxProcessIdentityResolver, ProcessIdentityError};
pub use clamd::{
    ClamdClient, ClamdClientError, ClamdProtocolError, ScanAuthorizer, ScanCoordinator,
    ScanCoordinatorConfig, ScanCoordinatorConfigError, ScanExecutionError, ScanObjectRegistry,
    ScanObjectResolver, ScanPeerIdentity, ScanSubmissionError, ScanTicket, ScanUidAllowList,
};

#[cfg(test)]
mod tests;
