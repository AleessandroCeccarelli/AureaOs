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
mod clamd;
mod ipc;
mod linux;
mod shield;

pub use aead::{KeyMaterialProvider, XChaCha20Poly1305Provider};
pub use clamd::{
    ClamdClient, ClamdClientError, ClamdProtocolError, PermissionBrokerScanAuthorizer,
    ScanAuthorizer, ScanCoordinator, ScanCoordinatorConfig, ScanCoordinatorConfigError,
    ScanEventRecorder, ScanExecutionError, ScanObjectRegistry, ScanObjectResolver,
    ScanPeerApplicationResolver, ScanPeerIdentity, ScanSubmissionError, ScanTicket,
    ScanUidAllowList, UnixPeerScanApplicationResolver,
};
pub use ipc::{
    BrokerEventRecorder, ScanTriggerAuthorizer, ShieldBrokerError, ShieldBrokerPolicy,
    ShieldIpcClient, ShieldIpcServer, ShieldScanBroker,
};
pub use linux::{
    ApplicationExecutable, ApplicationInstallManifestError, ParsedApplicationInstallManifest,
    RpmFileIdentity, RpmInstallProvenance, RpmPackageInstance, RpmProvenancePolicy,
    RpmSignerIdentity, VerifiedRpmPackage,
    parse_application_install_manifest, AUDIT_EOE_MESSAGE_TYPE, AUDIT_READLOG_GROUP, AuthenticatedDbusPermissionGate,
    AuditEvent, AuditEventCorrelator,
    AuditEventCorrelatorConfig, AuditEventCorrelatorError, AuditEventKey, AuditEventState,
    AuditFieldParseError, AuditIngestionBatch, AuditNetlinkMessage, AuditNumericFields,
    AuditRecord, AuditRecordError, AuditRecordKind, AuditRecordParseError, AuditSubjectError,
    FlatpakApplicationMetadata, FlatpakDeploymentResolver, FlatpakInstallationScope,
    FlatpakInstalledApplicationCatalog, FlatpakOriginPolicy, FlatpakSignatureMechanism,
    LinuxAuditIngestor, LinuxAuditIngestorError, LinuxAuditSource, LinuxAuditSourceError,
    LinuxInstalledUnixApplicationResolver, LinuxMountInfoEntry, LinuxProcessApplicationEvidence,
    LinuxProcessIdentityResolver, LogindSessionProviderError, LogindUnixPeerSessionProvider,
    LinuxSessionBusCallerResolver, DbusPermissionGateError, SessionBusCredentialProvider,
    SessionBusCredentialProviderError,
    MAX_AUDIT_DATAGRAM_BYTES, MAX_AUDIT_RECORD_BYTES, MAX_PENDING_AUDIT_RECORDS,
    MAX_RECORDS_PER_AUDIT_EVENT, ProcessIdentityError, SystemFlatpakBranchDirectory,
    SystemFlatpakDeployment, SystemFlatpakInstallation, SystemdCgroupUnitResolver,
    SystemdCgroupUnitResolverError, TrustedFlatpakDeployment, TrustedFlatpakDeploymentSource,
    TrustedInstalledApplicationCatalog, VerifiedFlatpakCommitSignature, VerifiedFlatpakDeployment,
    VerifiedSystemFlatpakDeployment, VerifiedSystemdUnit, open_system_flatpak_files_directory,
    open_system_flatpak_installation, parse_audit_datagram, parse_flatpak_application_metadata,
    parse_linux_mountinfo, parse_numeric_fields, pin_system_flatpak_deployment,
    read_system_flatpak_deployment_metadata, resolve_active_system_flatpak_deployment,
    resolve_event_subject, validate_system_flatpak_deployment_directory,
    verify_system_flatpak_commit,
};
pub use shield::{
    ShieldAuditJournal, ShieldAuditJournalError, ShieldDependency, ShieldDependencyEventRecorder,
    ShieldDependencyHealth, ShieldDependencyHealthMonitor, ShieldPersistence,
    ShieldPersistenceError, ShieldProtectionController, ShieldProtectionEventRecorder,
    ShieldRuntime, ShieldRuntimeConnectionError, ShieldSettingsStore, ShieldSettingsStoreError,
    SystemdShieldRuntime,
};

#[cfg(test)]
mod tests;
