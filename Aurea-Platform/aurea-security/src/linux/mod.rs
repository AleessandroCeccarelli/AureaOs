// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux security adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only adapters over Linux kernel interfaces.

mod application_manifest;
mod application_registry;
mod audit;
mod dbus_permission_gate;
mod flatpak_deployment;
mod flatpak_display_policy;
mod flatpak_filesystem;
mod flatpak_installation;
mod flatpak_ostree;
// These verified system adapters are implemented and tested, but their runtime
// consumer is being integrated in a later security-service milestone.
#[allow(dead_code)]
mod flatpak_policy;
#[allow(dead_code)]
mod flatpak_source;
mod image_application;
mod installed_application;
mod logind_session;
mod process_identity;
// RPM ownership lookup is a staged adapter; provenance verification remains
// separate and must be wired before this becomes a runtime attribution source.
#[allow(dead_code)]
mod rpm_catalog;
mod rpm_provenance;
mod rpm_provenance_ledger;
mod session_bus_caller;
mod session_bus_credentials;
mod systemd_scope;

pub use application_registry::{
    ApplicationRegistryError, ApplicationRegistryRecord, ApplicationRegistryStore,
    RegistryExecutable, RegistryPackageBackend,
};

pub use application_manifest::{
    ApplicationExecutable, ApplicationInstallManifestError, ParsedApplicationInstallManifest,
    parse_application_install_manifest,
};

pub use dbus_permission_gate::{AuthenticatedDbusPermissionGate, DbusPermissionGateError};

pub use audit::{
    AUDIT_EOE_MESSAGE_TYPE, AUDIT_READLOG_GROUP, AuditEvent, AuditEventCorrelator,
    AuditEventCorrelatorConfig, AuditEventCorrelatorError, AuditEventKey, AuditEventState,
    AuditFieldParseError, AuditIngestionBatch, AuditNetlinkMessage, AuditNumericFields,
    AuditRecord, AuditRecordError, AuditRecordKind, AuditRecordParseError, AuditSubjectError,
    LinuxAuditIngestor, LinuxAuditIngestorError, LinuxAuditSource, LinuxAuditSourceError,
    MAX_AUDIT_DATAGRAM_BYTES, MAX_AUDIT_RECORD_BYTES, MAX_PENDING_AUDIT_RECORDS,
    MAX_RECORDS_PER_AUDIT_EVENT, parse_audit_datagram, parse_numeric_fields, resolve_event_subject,
};

pub use flatpak_deployment::{
    FlatpakApplicationMetadata, FlatpakDeploymentResolver, FlatpakInstallationScope,
    FlatpakInstalledApplicationCatalog, FlatpakOriginPolicy, FlatpakSignatureMechanism,
    TrustedFlatpakDeployment, TrustedFlatpakDeploymentSource, VerifiedFlatpakCommitSignature,
    VerifiedFlatpakDeployment, parse_flatpak_application_metadata,
};

pub use flatpak_installation::{
    SystemFlatpakBranchDirectory, SystemFlatpakInstallation, open_system_flatpak_installation,
};

pub use flatpak_display_policy::{
    FlatpakDisplayRejection, FlatpakDisplayVerdict, evaluate_flatpak_display_access,
};
pub use flatpak_filesystem::{
    SystemFlatpakDeployment, open_system_flatpak_files_directory, pin_system_flatpak_deployment,
    read_system_flatpak_deployment_metadata, validate_system_flatpak_deployment_directory,
};

pub use process_identity::{
    LinuxProcessIdentityResolver, ProcessIdentityError, ResolvedWaylandPeer,
};

pub use rpm_provenance_ledger::{
    RpmExecutableAttributionError, RpmInstalledFileOwner, RpmProvenanceLedger,
    RpmProvenanceLedgerError, load_system_rpm_provenance_ledger,
    open_system_rpm_provenance_directory, parse_rpm_provenance_ledger, read_rpm_provenance_ledger,
};

pub use rpm_provenance::{
    RpmFileIdentity, RpmInstallProvenance, RpmPackageInstance, RpmProvenancePolicy,
    RpmSignerIdentity, VerifiedRpmPackage,
};

pub use session_bus_caller::{LinuxSessionBusCallerResolver, ResolvedSessionBusCaller};

pub use session_bus_credentials::{
    SessionBusCredentialProvider, SessionBusCredentialProviderError,
};

pub use logind_session::{LogindSessionProviderError, LogindUnixPeerSessionProvider};

pub use image_application::ImageInstalledApplicationCatalog;

pub use installed_application::{
    CompositeTrustedInstalledApplicationCatalog, LinuxInstalledUnixApplicationResolver,
    LinuxMountInfoEntry, LinuxProcessApplicationEvidence, TrustedInstalledApplicationCatalog,
    parse_linux_mountinfo,
};

pub use systemd_scope::{
    SystemdCgroupUnitResolver, SystemdCgroupUnitResolverError, VerifiedSystemdUnit,
};

pub use flatpak_ostree::{
    VerifiedSystemFlatpakDeployment, resolve_active_system_flatpak_deployment,
    verify_system_flatpak_commit,
};
