// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Names of the UnifiedPush D-Bus protocol. Kept together so that adapting to
//! a revision of the specification touches this file only.

pub(super) const DISTRIBUTOR_BUS_NAME: &str = "org.unifiedpush.Distributor.aureaos";
pub(super) const DISTRIBUTOR_PATH: &str = "/org/unifiedpush/Distributor";

pub(super) const CONNECTOR_PATH: &str = "/org/unifiedpush/Connector";
pub(super) const CONNECTOR_INTERFACE: &str = "org.unifiedpush.Connector1";
pub(super) const CONNECTOR_MESSAGE: &str = "Message";
pub(super) const CONNECTOR_NEW_ENDPOINT: &str = "NewEndpoint";

pub(super) const RESULT_SUCCESS: &str = "SUCCESS";
pub(super) const RESULT_REJECTED: &str = "REJECTED";
pub(super) const RESULT_FAILED: &str = "FAILED";
