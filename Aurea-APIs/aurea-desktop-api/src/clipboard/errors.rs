// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable error vocabulary shared by clipboard providers and clients.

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

/// One bounded event in an incremental clipboard transfer.
