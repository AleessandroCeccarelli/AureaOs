// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Device and output generation authority.

mod authority;

pub use authority::{
    KmsActiveOutputGeneration, KmsActivePresentationTargetGeneration, KmsGenerationAuthority,
    KmsGenerationError,
};
