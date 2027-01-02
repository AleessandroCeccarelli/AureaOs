// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Security implementation
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private implementation adapters for Aurea Security.
//!
//! This crate is not an application SDK. It implements the contracts from
//! aurea-desktop-api and is intended to be consumed only by trusted
//! AureaOS services. It deliberately contains no persistent key provider:
//! key material must be supplied by a separately reviewed platform adapter.

mod aead;
mod application_grants;
mod clamd;
mod ipc;
mod linux;
mod shield;

pub use aead::{KeyMaterialProvider, XChaCha20Poly1305Provider};
pub use application_grants::{
    RandomPermissionGrantIdGenerator, StorageGrantRepository, SystemPermissionClock,
};
pub use clamd::{
    ClamdClient, ClamdClientError, ClamdProtocolError, PermissionBrokerScanAuthorizer,
    ScanAuthorizer, ScanCoordinator, ScanCoordinatorConfig, ScanCoordinatorConfigError,
    ScanEventRecorder, ScanExecutionError, ScanObjectRegistry, ScanObjectResolver,
    ScanPeerApplicationResolver, ScanPeerIdentity, ScanSubmissionError, ScanTicket,
    ScanUidAllowList, UnixPeerScanApplicationResolver,
};
pub use ipc::{
    BrokerEventRecorder, DenyUnverifiedPreExecutionTriggers, ScanTriggerAuthorizer,
    ShieldBrokerError, ShieldBrokerPolicy, ShieldIpcClient, ShieldIpcServer, ShieldScanBroker,
};
pub use linux::{
    AUDIT_EOE_MESSAGE_TYPE, AUDIT_READLOG_GROUP, ApplicationExecutable,
    ApplicationInstallManifestError, ApplicationRegistryError, ApplicationRegistryRecord,
    ApplicationRegistryStore, AuditEvent, AuditEventCorrelator, AuditEventCorrelatorConfig,
    AuditEventCorrelatorError, AuditEventKey, AuditEventState, AuditFieldParseError,
    AuditIngestionBatch, AuditNetlinkMessage, AuditNumericFields, AuditRecord, AuditRecordError,
    AuditRecordKind, AuditRecordParseError, AuditSubjectError, AuthenticatedDbusPermissionGate,
    CompositeTrustedInstalledApplicationCatalog, DbusPermissionGateError,
    FlatpakApplicationMetadata, FlatpakDeploymentResolver, FlatpakDisplayRejection,
    FlatpakDisplayVerdict, FlatpakInstallationScope, FlatpakInstalledApplicationCatalog,
    FlatpakOriginPolicy, FlatpakSignatureMechanism, ImageInstalledApplicationCatalog,
    LinuxAuditIngestor, LinuxAuditIngestorError, LinuxAuditSource, LinuxAuditSourceError,
    LinuxInstalledUnixApplicationResolver, LinuxMountInfoEntry, LinuxProcessApplicationEvidence,
    LinuxProcessIdentityResolver, LinuxSessionBusCallerResolver, LogindSessionProviderError,
    LogindUnixPeerSessionProvider, MAX_AUDIT_DATAGRAM_BYTES, MAX_AUDIT_RECORD_BYTES,
    MAX_PENDING_AUDIT_RECORDS, MAX_RECORDS_PER_AUDIT_EVENT, ParsedApplicationInstallManifest,
    ProcessIdentityError, RegistryExecutable, RegistryPackageBackend, ResolvedSessionBusCaller,
    ResolvedWaylandPeer, RpmExecutableAttributionError, RpmFileIdentity, RpmInstallProvenance,
    RpmInstalledFileOwner, RpmPackageInstance, RpmProvenanceLedger, RpmProvenanceLedgerError,
    RpmProvenancePolicy, RpmSignerIdentity, SessionBusCredentialProvider,
    SessionBusCredentialProviderError, SystemFlatpakBranchDirectory, SystemFlatpakDeployment,
    SystemFlatpakInstallation, SystemdCgroupUnitResolver, SystemdCgroupUnitResolverError,
    TrustedFlatpakDeployment, TrustedFlatpakDeploymentSource, TrustedInstalledApplicationCatalog,
    VerifiedFlatpakCommitSignature, VerifiedFlatpakDeployment, VerifiedRpmPackage,
    VerifiedSystemFlatpakDeployment, VerifiedSystemdUnit, evaluate_flatpak_display_access,
    load_system_rpm_provenance_ledger, open_system_flatpak_files_directory,
    open_system_flatpak_installation, open_system_rpm_provenance_directory,
    parse_application_install_manifest, parse_audit_datagram, parse_flatpak_application_metadata,
    parse_linux_mountinfo, parse_numeric_fields, parse_rpm_provenance_ledger,
    pin_system_flatpak_deployment, read_rpm_provenance_ledger,
    read_system_flatpak_deployment_metadata, resolve_active_system_flatpak_deployment,
    resolve_event_subject, validate_system_flatpak_deployment_directory,
    verify_system_flatpak_commit,
};
pub use shield::{
    ShieldAuditJournal, ShieldAuditJournalError, ShieldDependency, ShieldDependencyEventRecorder,
    ShieldDependencyHealth, ShieldDependencyHealthMonitor, ShieldPersistence,
    ShieldPersistenceError, ShieldProtectionController, ShieldProtectionEventRecorder,
    ShieldRuntime, ShieldRuntimeConnectionError, ShieldService, ShieldSettingsStore, ShieldSettingsStoreError,
    SystemdShieldRuntime,
};

#[cfg(test)]
#[path = "../tests/unit/security.rs"]
mod tests;
