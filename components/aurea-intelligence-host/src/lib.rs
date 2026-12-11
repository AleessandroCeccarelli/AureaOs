// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — trusted Aurea Intelligence host boundary
// Copyright (C) 2026 Alessandro Ceccarelli

//! Security-sensitive identity boundary for the future Aurea Intelligence
//! system host. This crate is deliberately separate from the public desktop
//! application SDK and must remain free of provider SDK dependencies.

mod host_identity;

pub use host_identity::{
    AuthenticatedAureaIntelligenceHost, AureaIntelligenceHostVerifier,
    AureaIntelligenceIdentityError, AureaIntelligencePeerCredentialProvider,
    AureaIntelligencePeerCredentials, AuthenticatedAureaIntelligenceHostResolver,
    VerifiedAureaIntelligenceService,
};
