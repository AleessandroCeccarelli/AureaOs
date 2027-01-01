// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable ownership and security rules for compositor operations.

use super::{DomainOwner, OwnershipRule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositorRule {
    /// Surface creation, lifecycle and presentation are owned by the compositor.
    CompositorOwnsSurfaceLifecycle,
    /// Focus, stacking, workspace and z-order are resolved by compositor policy.
    CompositorOwnsWindowState,
    /// Applications request typed operations and cannot mutate compositor state directly.
    TypedOperationsOnly,
    /// Every surface and window operation is bound to an authenticated application owner.
    EnforceSurfaceOwnership,
    /// Cross-application interaction is mediated by compositor-owned protocols and policy.
    MediateCrossApplicationInteraction,
    /// Stale surface and buffer references are rejected after lifecycle changes.
    RejectStaleSurfaceResources,
    /// Clients cannot select or replace the compositor's hardware/rendering authority.
    NoClientBackendControl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompositorPolicy {
    ownership: OwnershipRule,
    rules: [CompositorRule; 7],
}

impl CompositorPolicy {
    pub(crate) const fn aureaos() -> Self {
        Self {
            ownership: OwnershipRule::new("compositor", DomainOwner::Compositor, false),
            rules: [
                CompositorRule::CompositorOwnsSurfaceLifecycle,
                CompositorRule::CompositorOwnsWindowState,
                CompositorRule::TypedOperationsOnly,
                CompositorRule::EnforceSurfaceOwnership,
                CompositorRule::MediateCrossApplicationInteraction,
                CompositorRule::RejectStaleSurfaceResources,
                CompositorRule::NoClientBackendControl,
            ],
        }
    }

    pub const fn ownership(&self) -> OwnershipRule { self.ownership }
    pub const fn rules(&self) -> &[CompositorRule; 7] { &self.rules }
}
