// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — ClamD protocol adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private ClamD protocol implementation. Never expose this module to apps.

mod client;
mod coordinator;
mod permission_authorizer;
mod protocol;
mod resolver;

pub use client::{ClamdClient, ClamdClientError, ScanObjectResolver, ScanPeerIdentity};
pub use coordinator::{
    ScanAuthorizer, ScanCoordinator, ScanCoordinatorConfig, ScanCoordinatorConfigError,
    ScanEventRecorder, ScanExecutionError, ScanSubmissionError, ScanTicket, ScanUidAllowList,
};
pub use permission_authorizer::{
    PermissionBrokerScanAuthorizer, ScanPeerApplicationResolver,
    UnixPeerScanApplicationResolver,
};
pub use protocol::ClamdProtocolError;
pub use resolver::ScanObjectRegistry;
