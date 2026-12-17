// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable error vocabulary shared by clipboard providers and clients.

/// Typed failures shared by clipboard clients and providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardError {
    InvalidMimeType,
    InvalidOffer,
    DuplicateMimeType,
    UnsupportedMimeType,
    PermissionRequired,
    PermissionDenied,
    OfferChanged,
    TransferTooLarge,
    ChunkTooLarge,
    TransferClosed,
    TooManyTransfers,
    ProviderUnavailable,
    TransportFailure,
}
