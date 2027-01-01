// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Immutable system-wide rules governing shared AureaOS contracts.
//!
//! This module is the normative API contract. Services implement these rules;
//! applications consume the published providers and must not replace them with
//! private system-wide policy, discovery or fallback implementations.

mod application;
mod compositor;
mod display;
mod appearance;
mod ownership;
mod input;
mod human_interfaces;
mod policy;
mod resources;
mod security;
mod transport;
mod typography;
mod version;

pub use application::{ApplicationConsumptionPolicy, ApplicationRule};
pub use compositor::{CompositorPolicy, CompositorRule};
pub use display::{DisplayPolicy, DisplayRule};
pub use appearance::{AppearancePolicy, AppearanceRule};
pub use ownership::{DomainOwner, OwnershipRule};
pub use input::{InputPolicy, InputRule};
pub use human_interfaces::{HumanInterfacesPolicy, HumanInterfacesRule};
pub use policy::{AUREAOS_SYSTEM_POLICY, SystemPolicy};
pub use resources::{ResourcePolicy, ResourceRule};
pub use security::{SecurityPolicy, SecurityRule};
pub use transport::{TransportPolicy, TransportRule};
pub use typography::{TypographyPolicy, TypographyRule};
pub use version::{ContractVersion, SYSTEM_POLICY_API_VERSION};
