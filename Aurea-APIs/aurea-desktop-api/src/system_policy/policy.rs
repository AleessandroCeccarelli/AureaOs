// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Canonical immutable AureaOS system policy descriptor.

use super::{
    ApplicationConsumptionPolicy, AppearancePolicy, CompositorPolicy, ContractVersion,
    DisplayPolicy, HumanInterfacesPolicy, InputPolicy, ProductIndependencePolicy, ResourcePolicy, SecurityPolicy,
    TransportPolicy, TypographyPolicy, SYSTEM_POLICY_API_VERSION,
};
use crate::application::{CapabilityPolicy, AUREAOS_CAPABILITY_POLICY};

/// Complete read-only description of the system-wide rules every service and
/// application must follow. There is deliberately no public constructor,
/// mutation API, runtime override map or per-service policy replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemPolicy {
    version: ContractVersion,
    appearance: AppearancePolicy,
    input: InputPolicy,
    human_interfaces: HumanInterfacesPolicy,
    display: DisplayPolicy,
    compositor: CompositorPolicy,
    typography: TypographyPolicy,
    transport: TransportPolicy,
    security: SecurityPolicy,
    applications: ApplicationConsumptionPolicy,
    resources: ResourcePolicy,
    product_independence: ProductIndependencePolicy,
}

impl SystemPolicy {
    const fn canonical() -> Self {
        Self {
            version: SYSTEM_POLICY_API_VERSION,
            appearance: AppearancePolicy::aureaos(),
            input: InputPolicy::aureaos(),
            human_interfaces: HumanInterfacesPolicy::aureaos(),
            display: DisplayPolicy::aureaos(),
            compositor: CompositorPolicy::aureaos(),
            typography: TypographyPolicy::aureaos(),
            transport: TransportPolicy::aureaos(),
            security: SecurityPolicy::aureaos(),
            applications: ApplicationConsumptionPolicy::aureaos(),
            resources: ResourcePolicy::aureaos(),
            product_independence: ProductIndependencePolicy::aureaos(),
        }
    }

    pub const fn version(&self) -> ContractVersion { self.version }
    pub const fn appearance(&self) -> &AppearancePolicy { &self.appearance }
    pub const fn input(&self) -> &InputPolicy { &self.input }
    pub const fn human_interfaces(&self) -> &HumanInterfacesPolicy { &self.human_interfaces }
    pub const fn display(&self) -> &DisplayPolicy { &self.display }
    pub const fn compositor(&self) -> &CompositorPolicy { &self.compositor }
    pub const fn typography(&self) -> &TypographyPolicy { &self.typography }
    pub const fn transport(&self) -> &TransportPolicy { &self.transport }
    pub const fn security(&self) -> &SecurityPolicy { &self.security }
    pub const fn applications(&self) -> &ApplicationConsumptionPolicy { &self.applications }
    pub const fn resources(&self) -> &ResourcePolicy { &self.resources }
    pub const fn product_independence(&self) -> &ProductIndependencePolicy { &self.product_independence }

    /// Returns the single immutable capability policy shared by all brokers.
    /// Grant records remain mutable runtime state in the authoritative store;
    /// this rule set never changes during the process lifetime.
    pub fn capability_policy(&self) -> &'static CapabilityPolicy {
        &AUREAOS_CAPABILITY_POLICY
    }
}

/// The single canonical policy for every AureaOS component.
pub static AUREAOS_SYSTEM_POLICY: SystemPolicy = SystemPolicy::canonical();
