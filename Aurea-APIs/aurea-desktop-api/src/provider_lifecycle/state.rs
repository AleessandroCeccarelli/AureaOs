// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Explicit provider availability and lifecycle outcomes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderState {
    Uninitialized,
    Ready,
    Stale,
    Disconnected,
    Unavailable,
    Denied,
    Incompatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderLifecycleError {
    WrongProvider,
    IncompatibleVersion,
    StaleGeneration,
    SnapshotRequired,
    SnapshotDoesNotCoverInvalidation,
}
