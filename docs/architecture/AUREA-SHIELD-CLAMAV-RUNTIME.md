<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — ClamAV runtime integration

- Status (2027-01-02): Fedora 45 packaged ClamAV 1.4.7 remains the selected host engine; the private ClamAV 1.5.5 RPM and its private services are retired. The bounded Rust ClamD INSTREAM adapter, process-pinned Shield IPC transport, scan coordinator, object registry and broker facade are implemented. `ShieldService` is now composed inside the Aurea Shell process using the same session-wide `PermissionBroker`; the Shell owns its worker and waits for a one-shot readiness result emitted only after ClamD availability and health checks succeed. The worker is stopped and joined during orderly Shell shutdown. This closes the former separate-process broker identity mismatch for this in-process composition; it does not yet make Shield production-ready. Startup requires the system-managed `clamd@scan.service` to already be active; the unprivileged Shell only observes its state and never calls systemd StartUnit/StopUnit. The Fedora ClamD profile and signature database must be provisioned, and the Shell process must have the required ClamD socket access, the trusted installed-image application catalog being valid on the target image, and a production authoritative execution-intent `ScanTriggerAuthorizer` being supplied. RPM/Flatpak application provenance, SELinux policy, service privilege separation, and live runtime validation remain integration gates. Do not describe scanning as operational until those gates are closed. SCM_RIGHTS remains part of application-to-broker descriptor registration; it is no longer used for broker-to-ClamD transport.
- Date: 2026-12-12.

## Live ISO packaging boundary

The Fedora Live image installs the official `clamav`, `clamd` and
`clamav-freshclam` packages so the selected scanning engine and updater
binaries are present for integration work. It also installs the reviewed
reference profile at
`/usr/share/aureaos/shield/clamd.conf.reference` and exposes the explicit
provisioning utility as `aurea-shield-clamd-config`.

This is deliberately a payload-only integration stage:

- The image does not overwrite `/etc/clamd.d/scan.conf`.
- The image does not enable or start `clamd@scan.service` or
  `clamav-freshclam.service`.
- The image does not add desktop users to `virusgroup` or expose ClamD's
  private socket.
- The image does not claim that signature databases are already populated or
  that scanning is operational.
- The provisioning utility remains an explicit administrator action and
  refuses conflicting active directives. Its `--check` also requires the
  Fedora ClamD package, identities and database directory to exist.

The Live image can therefore carry the supported engine without prematurely
activating a scanner whose trusted broker, authorization, persistent storage,
SELinux policy and service lifecycle are not yet complete. The ISO validator
checks the installed binaries, Fedora unit template, reference profile and
provisioning command, and rejects accidental service enablement.
- Platform target: AureaOS Roma, Fedora Linux 45.
- Engine: Fedora-packaged ClamAV 1.4.7; AureaOS does not replace Fedora binaries or libraries.
- Parent: [Aurea Shield — Active Defense](AUREA-SHIELD-ACTIVE-DEFENSE.md).
- Related: [Threat Intelligence Store](AUREA-SHIELD-THREAT-INTELLIGENCE.md).

## 1A. Resource-aware operation

ClamD remains a shared, long-lived scanning service; applications submit bounded requests through the Aurea Shield broker and never start a scanner per file. The broker owns bounded admission, worker concurrency, cancellation and overload behavior. ClamAV's own daemon limits and systemd/cgroup service limits provide additional hard ceilings. The coordinator's pause-and-drain gate is the required first step before stopping the scanner; a timeout must leave the daemon running and protection state degraded until outstanding work is resolved. The coordinator also caps queued plus active requests at eight per authenticated process instance (PID/UID/GID/start time), independently of the global bounded queue; the separate object registry retains its 64-object per-process and 4096-object global limits. Its bounded scheduler uses broker-derived classes with a weighted service cycle (three PreExecution slots, two OnDemand slots and one BackgroundRevalidation slot) and round-robin process rotation within each class. The private IPC protocol carries the semantic trigger only; the broker derives the work class, so callers cannot directly submit a work-class value. The trigger remains request input and must be validated against trusted application identity/capability policy before production activation; the current UID allow-list is not sufficient to authenticate trigger semantics.

Shield audit startup also fails closed if the sequence metadata is absent while event records remain in the audit namespace; it must not restart at sequence 1 and overwrite orphaned evidence. The journal and settings use separate durable archives with independent limits. Runtime dependency-health transitions are also part of the audit boundary: if a required transition cannot be durably recorded, the health monitor reports `AuditEventLoss` and the runtime does not reopen scan admission. Repeated observations of an unchanged state remain deduplicated. The production-shaped `ShieldService` composition now constructs this monitor with the same durable `ShieldAuditJournal` used by scan and broker events and injects it into `SystemdShieldRuntime`; the fail-closed behavior is therefore connected in the Shell-owned composition rather than being an unused adapter capability.

The user-facing protection preference is defined by `ShieldProtectionSettings`: new installations default to enabled with the Balanced profile. The Shell composition now maps the persisted profile into bounded coordinator and per-scan resource ceilings: Essential uses 1 worker/4 queued jobs and lower CPU, memory, I/O, file-size and archive-depth limits; Balanced uses 2 workers/8 queued jobs; Advanced uses 4 workers/12 queued jobs and higher but still finite per-scan limits. These are initial conservative policy ceilings, not hardware-benchmarked performance promises; supported-hardware measurement is still required before treating them as final contractual values. Essential, Balanced and Advanced tune Aurea Shield-owned background work and scan scheduling only. Disabling the additional layer must not disable SELinux, Unix permissions, systemd sandboxing, seccomp or other Fedora/Linux baseline controls. Preference persistence and safe service lifecycle transitions are platform-service work; the Settings UI must not claim protection is active until required services report healthy. The runtime adapter observes Fedora's `clamd@scan.service` without attempting privileged lifecycle changes and requires it to be active plus a successful ClamD PING before reopening scan admission. The complete broker service composition and Fedora configuration provisioning are not yet installed, so this is not a claim that the scanner is already operational on the host. Fedora's FreshClam service is independent and is never started or stopped by Shield.

## 1. Scope and ownership

Fedora-packaged ClamAV 1.4.7 is the selected file-scanning engine for the current Aurea Shield runtime. The earlier private ClamAV 1.5.5 RPM design is historical and is not part of the current deployment. It is an upstream native engine, not a Rust implementation and not a replacement for AureaOS security policy.

AureaOS owns:
- service lifecycle, identities, sandboxing and resource limits;
- authorization, audit, user consent and Security Center presentation;
- the local IPC boundary and stable Rust service contracts;
- update scheduling, health reporting and failure policy.

ClamAV owns:
- file-format parsing and signature matching;
- CVD database loading and engine-specific verification;
- FreshClam's upstream-compatible retrieval and database update mechanics.

The engine is replaceable behind the Aurea Shield scanner adapter. Applications must never invoke ClamAV executables directly or receive direct write access to its database.

## 2. Package boundary — Fedora-owned runtime

The earlier private `aurea-shield-clamav` RPM, private executable prefix and custom ClamD/FreshClam units are retired. The directory `packaging/aurea-shield-clamav/` now contains only AureaOS integration documentation and a reference ClamD profile; it does not build or install ClamAV.

The selected host components are Fedora packages:

- `clamav` / `clamav-lib`: ClamAV utilities and libraries;
- `clamd`: `/usr/bin/clamd` and Fedora's `clamd@.service` template;
- `clamav-freshclam`: Fedora's FreshClam updater and `clamav-freshclam.service`.

Current host integration points:

- Scanner unit: `clamd@scan.service`.
- Scanner configuration: `/etc/clamd.d/scan.conf`.
- Scanner socket: `/run/clamd.scan/clamd.sock`.
- Signature database: `/var/lib/clamav`.
- Scanner account: `clamscan` (selected by the Fedora ClamD configuration).
- Socket group: `virusgroup`.
- FreshClam unit/configuration: `clamav-freshclam.service` / `/etc/freshclam.conf`, managed by Fedora and independently of Shield.

AureaOS must not replace Fedora binaries, packages, unit files, DNF repositories or the administrator's FreshClam policy. Shield does not start, stop, reconfigure or schedule FreshClam.

## 3. ClamD socket and broker permissions

Fedora's `clamd.scan` runtime directory is provisioned by the package's tmpfiles rule as `clamscan:virusgroup`, mode `0710`. The ClamD profile must explicitly configure:

```ini
User clamscan
DatabaseDirectory /var/lib/clamav
LocalSocket /run/clamd.scan/clamd.sock
LocalSocketGroup virusgroup
LocalSocketMode 660
StreamMaxLength 100M
```

The repository's `packaging/aurea-shield-clamav/clamd.conf` is a reference profile, not an automatically installed replacement for `/etc/clamd.d/scan.conf`. The inspected host configuration currently contains `User clamscan`, while the socket and database directives remain commented. `tools/security/configure-fedora-clamd.sh` now provides a read-only `--check` and an explicit `--apply` path: it preserves unrelated lines, refuses active conflicts/duplicates and TCP listeners, backs up the original profile, and atomically adds only missing required directives. It does not start or enable ClamD or FreshClam. ClamD must not be enabled for Shield until the resulting configuration and runtime socket permissions have been verified.

The future Aurea Shield broker systemd unit must include `SupplementaryGroups=virusgroup`. This grants the broker process the group access required to connect to the socket when ClamD creates it with group `virusgroup` and mode `0660`. Do not add ordinary desktop users or applications to `virusgroup`; do not make the socket world-accessible. No broker service unit currently exists, so this group assignment is an explicit integration requirement, not an implemented service setting.

## 4. Runtime lifecycle

`SystemdShieldRuntime` uses systemd's native D-Bus API; it does not invoke
`systemctl` or a shell. Shell has no authority to start, stop, reconfigure or
reschedule the system-managed ClamD/FreshClam units. Its current lifecycle
contract is:

1. Inspect `/var/lib/clamav` without following database-file symlinks. A
   usable signature set requires regular `main.*.cvd`/`.cld` and
   `daily.*.cvd`/`.cld` files; an unreadable directory or failed entry
   inspection is treated as unavailable.
2. Determine whether `clamd@scan.service` is already active through the
   read-only systemd D-Bus API.
3. Send ClamD `PING`; only after the unit is active and the protocol health
   check succeeds may Shield reopen scan admission.
4. When the persisted user preference is disabled, keep scan admission closed
   and use the normal pause-and-drain path. The system-managed daemon is not
   stopped by Shield.
5. On deactivation, pause admission and drain queued/active scans. A drain
   timeout leaves admission closed and reports incomplete shutdown.
6. Never start or stop `clamav-freshclam.service`.

If the signature database is missing/unreadable, the unit is inactive, or the
socket is missing, inaccessible or unresponsive, scanning remains unavailable;
the broker must not fall back to a pathname-based scanner invocation. This applies to revalidation as well as initial startup: if a later activation check fails after admission was previously open, the runtime closes admission and drains outstanding Shield work before returning the degradation. If draining cannot complete, it reports `ShutdownIncomplete` rather than leaving the previous admission state in place.

While the IPC endpoint is serving, `ShieldService` runs periodic
five-second dependency revalidation on a dedicated, joined health worker,
separate from the IPC accept loop. Systemd D-Bus and ClamD checks are
synchronous and may block; isolating them prevents a slow dependency from
starving new IPC accepts. The runtime serializes activation and deactivation
transitions with one lifecycle lock. The service and health worker share the
same owned shutdown signal: the worker checks it before starting each
revalidation and again immediately after a potentially blocking activation.
If shutdown was requested during that activation, the worker closes scan
admission and exits instead of allowing a late health tick to reopen it. The
service joins the worker before its final deactivation, and worker panic or
incomplete drain is surfaced as a service error. The check re-reads the
database directory, observes the systemd unit and sends ClamD PING; it does
not rely on the startup result as a permanent health assertion. A failed
check closes scan admission and attempts to drain work, while the IPC endpoint
remains available and scans are rejected. Later checks may restore admission
only while shutdown has not been requested and only after all prerequisites
pass again. Audit transition failure remains fail-closed and prevents
admission from reopening. The coordinator also exposes the health of its
durable scan-finding recorder: if persisting a detected-threat event fails,
the coordinator's audit health becomes permanently unhealthy for that service
lifetime. Every runtime revalidation checks this state before scanner/database
health and refuses to reopen admission with `AuditEventLoss`, even if ClamD
remains responsive.

Effective protection-state transitions are now written by the Shell-owned
`ShieldService` composition itself, using the same `ShieldAuditJournal`
as scan, broker and dependency events. The service records
`Starting -> Active` before publishing readiness, records each distinct
`Active -> Degraded(reason)` and `Degraded(reason) -> Active` transition
after the runtime has confirmed the effective posture, and records the final
`Disabled` or `Degraded(ShutdownIncomplete)` state after shutdown. If a
state-transition write fails during operation, the health worker requests
service shutdown and closes scan admission rather than continuing with an
unverifiable posture. Failure to record the initial active state prevents
readiness; failure to create the health worker triggers activation rollback
and a corresponding final-state journal attempt. Repeated identical effective
states are deduplicated. The service also publishes those confirmed
states through the technology-independent
`ShieldProtectionStatusController` in `aurea-desktop-api`. Its immutable
snapshot pairs the effective state with a monotonic revision; unchanged states
do not advance the revision, and revision exhaustion fails closed without
wrapping. The Shell retains the shared controller for the session and exposes
the latest snapshot through its runtime boundary, so Settings and future
presentation consumers can read service-confirmed posture rather than infer
health from saved preferences or log text. The Shell session loop consumes
revision changes and publishes one system notification when protection enters
a degraded state, then one recovery notification only after the service
confirms `Active`. Degradation alerts use critical system urgency and include
the typed degradation reason; recovery alerts use normal urgency. Startup and
ordinary shutdown are silent. Each revision is consumed once, so a failed
notification publish is logged but does not create a repeated alert storm.
This connects Shield state changes to the existing notification service and
policy; the visual toast/OSD sink and dedicated accessible Settings status
surface remain independent presentation work and are not claimed complete.

System Settings now registers `privacy-shield-protection` under the unified
Privacy & Security category with `InProgress` availability. This is
intentional: the Shell has a trusted snapshot accessor and transition
notifications, but the dedicated Security Center page, profile controls,
last-recovery presentation and accessible live status rendering are not yet
connected. The registry must not advertise this module as Ready until those
user-facing controls consume the service-owned effective state and their
failure/unavailable paths are implemented.

The Shell lifecycle is now split into a session manager and a dedicated
`shield_services/supervisor` module. The supervisor retains the durable
`ShieldSettingsStore`, shared audit journal, session permission authority,
socket path and current service worker. Its internal `reconfigure` operation
serializes transitions: it joins the old worker (thereby waiting for IPC
server destruction and socket removal), commits the requested preference,
rebuilds the profile-derived scanner/broker graph, and waits for readiness.
If persistence or replacement startup fails, it attempts to restore and
restart the previous preference. A shutdown error also triggers an attempt
to restore the previous running configuration. If rollback cannot be
completed, the operation returns the combined failures and leaves no worker
advertised as active.

The supervisor now runs on its own named Shell-owned worker thread and
accepts a bounded typed command protocol over an in-process channel.
`Reconfigure` carries a `ShieldProtectionSettings` value and a one-shot
reply channel; `Shutdown` also has an explicit completion reply. The worker
alone owns `ShieldSettingsStore` and the active service, so concurrent
callers cannot mutate persistence or race socket replacement. The manager
waits for the initial readiness handshake, and shutdown joins the supervisor
worker. Repeated shutdown is idempotent.

The stable desktop API now defines a dedicated Shield Settings command
capability. It queues a complete `ShieldProtectionSettings` value and returns
a receiver for the typed completion result; it does not expose storage,
scanner limits, broker policy, socket paths or service internals. Shell owns
the matching receiver and dispatches queued updates on its session loop. The
session loop only queues each request to the supervisor and monitors its
completion on a separate worker, so draining/rebuilding the scanner graph
does not block ordinary desktop event dispatch. The supervisor remains the
sole serializer of transitions and the original Settings caller receives
the actual result.

The transitional compositor dependency contract now carries both the
trusted settings command capability and a clone of the effective-state
controller. Settings consumers therefore have a paired command/read boundary:
preference requests are submitted through the capability, while the displayed
protection posture is read from the revisioned status snapshot. Both values
are supplied only when the Shell successfully starts the Shield service; an
unavailable service does not receive a pretend functional Settings binding.
The current native worker still retains this transitional bundle without
implementing the dedicated Settings page, so this is a completed dependency
handoff, not a completed UI integration.

The capability is currently retained in the legacy compositor dependency
bundle, whose native adapter still retains the bundle without consuming the
Settings capability. The dedicated Settings page and its accessible status
surface do not yet exist as a connected consumer. Until that page is
connected to the command capability and effective Shield snapshot, the
module remains `InProgress`; profile changes are not available through a
completed user-facing workflow. The supervisor transition and rollback
paths have not yet been build- or runtime-validated.

Systemd observation uses a dedicated zbus blocking connection configured with a two-second method-call timeout. The periodic health worker also emits session diagnostics only when the degradation state changes, and emits a recovery diagnostic when dependencies become healthy again; it continues revalidation so transient outages can recover without restarting Shell.  Both `GetUnit` and the subsequent `ActiveState` property read therefore have a finite response deadline; a timeout is treated as scanner unavailability and keeps scan admission closed. ClamD transport deadlines are bounded independently of the IPC accept loop. The Unix-socket connection uses a nonblocking connect followed by a bounded poll and checks `SO_ERROR` before returning a stream; it does not rely on an unbounded blocking `UnixStream::connect`. Health PING uses a two-second connection deadline and a separate absolute two-second response deadline, with short read polling so a peer that trickles bytes cannot extend the check indefinitely. Scan connections are bounded by the remaining request wall-time budget, capped at two seconds. These limits prevent a stalled local socket connection or a slow PING response from holding the health worker indefinitely.

The Shell now acts as the in-process composition owner: `ShieldServicesManager` builds the service graph with the exact broker handle owned by `SystemPermissionManager`, starts a dedicated service worker and waits for the runtime readiness handshake. Readiness is published only after the periodic dependency-health worker has also started successfully; if that worker cannot be created, startup reports failure and attempts to roll back activation. The health worker is stopped and joined before final runtime deactivation, and the owning service worker is joined as part of Shell shutdown. This avoids forwarding an untrusted PID/UID/application/session tuple over ordinary D-Bus and preserves the socket-derived peer identity through the broker authorization adapter. A standalone daemon is still not implemented and must not be added by passing caller identity as ordinary D-Bus arguments. The remaining deployment work is to implement a narrowly scoped privileged system-service lifecycle owner for the scanner (or an equivalent administrator-managed activation contract), provision and verify the ClamD profile/database/socket group, supply the production trigger validator and complete installed-app provenance, and add/validate the corresponding SELinux and runtime policy. Until those gates are closed, do not describe scanning as operational.

## 5. ClamD INSTREAM transport

The ClamD client in `Aurea-Platform/aurea-security/src/clamd/` sends `zINSTREAM\\0`, followed by length-prefixed data chunks and a zero-length terminator. It uses 64 KiB chunks and enforces the lower of the request's file-size budget, request I/O budget and the hard 100 MiB client ceiling. The ClamD configuration's `StreamMaxLength 100M` must remain aligned with that ceiling.

The client accepts only an already-open, read-only regular-file descriptor resolved by the trusted broker. It uses positioned reads, never sends a path, bounds reply size and wall time, checks cancellation between I/O operations, and compares device, inode, size, mtime and ctime before and after the transfer/scan. A detected change produces `ObjectChangedDuringScan`, never a clean verdict. A transport or daemon error is not converted into Clean.

Keep the two descriptor-transfer boundaries distinct:

- **Application to Aurea Shield broker:** the private broker IPC uses `SCM_RIGHTS` to register an already-open descriptor. The broker authenticates the Unix peer and resolves an opaque handle under policy.
- **Aurea Shield broker to ClamD:** the broker streams file bytes using ClamD `INSTREAM`. It does not use ClamD `FILDES` or `SCM_RIGHTS`.

There is no pathname fallback. Do not expose the raw ClamAV socket to third-party applications.

## 6. Detached-signature enforcement

Fedora's selected ClamAV 1.4.7 runtime does not use the isolated 1.5.5-only `CVDCertsDirectory` and `FIPSCryptoHashLimits` configuration that was exercised in the earlier local engineering experiment. Do not claim detached `.sign` enforcement is active on the Fedora host. AureaOS's stricter detached-signature acceptance policy remains a separate future update-pipeline requirement; until an implementation compatible with the selected Fedora packages is reviewed, report the limitation rather than silently claiming that requirement is met.

The earlier local ClamAV 1.5.5 signature-verification experiment is historical evidence for the exact artifacts tested only. It is not the active engine, package, service or update pipeline.
 


ClamD's Unix socket is private to the Aurea Shield broker. It is not a public application API.

The broker boundary:
- must authenticate the calling service/application using AureaOS identity and authorization;
- must require the application's current `ApplicationCapability::SecurityScan` grant for every scan request; a manifest declaration or cached grant record is never authorization;
- must not treat a client-supplied trigger as trusted execution context; trigger semantics must be checked against authoritative platform state before a request is assigned PreExecution priority;
- accepts the technology-independent `ScanRequest` contract from `Aurea-APIs/aurea-desktop-api/src/security/scan.rs`;
- resolves the opaque `ScanObjectHandle` only through its authorized handle table via `ScanObjectResolver`; the handle is not a path, inode or bearer capability by itself;
- validates file identity, file size/type and policy before submitting work;
- translates ClamAV results into stable AureaOS scan outcomes;
- records provenance, database version and scan limitations;
- prevents applications from choosing arbitrary ClamAV command-line options;
- controls quarantine and all remediation separately from the scanner process.

The broker must not trust a pathname supplied by an untrusted client without resolving it under the platform's file-access policy. The initial private client lives in `Aurea-Platform/aurea-security/src/clamd/`. `ScanObjectRegistry` stores only already-open read-only regular-file descriptors, assigns random opaque handles, binds them to the exact registering kernel peer identity (PID/UID/GID), supports revocation and caps its table at 4096 entries globally and 64 handles per authenticated process. It never accepts a path. `ScanPeerIdentity::from_unix_stream` reads Linux `SO_PEERPIDFD` and `SO_PEERCRED` from the accepted AF_UNIX socket, retains the kernel-issued pidfd for the connection lifetime and fails closed if the option is unsupported or the peer has exited. The pidfd is checked around authorization and scan operations, including while a request is in flight; no PID-only or post-hoc `pidfd_open` fallback exists. This transport therefore requires Linux 6.5 or newer. The trusted IPC server must never trust UID/PID fields from a request payload. `ScanUidAllowList` provides a minimal UID admission policy; production integration must replace or wrap it with AureaOS capability, application identity and consent policy. `ScanCoordinator` uses a fixed worker pool and bounded queue, rejects overload immediately, and provides cooperative cancellation while waiting for ClamD replies. The ClamD client rejects writable and `O_PATH` descriptors, non-regular files and files above the request size budget, streams bounded file bytes using ClamD `INSTREAM`, connects only to `/run/clamd.scan/clamd.sock`, bounds reply size and maps daemon replies into `ScanVerdict`. The transport never sends a filesystem path and has no path-based fallback. It compares device, inode, size, modification time and change time before and after scanning; any detected metadata change yields `ObjectChangedDuringScan` rather than a clean verdict. Connection establishment remains blocking; CPU, memory and I/O ceilings are not yet enforced per individual request and remain global daemon/systemd controls. The ClamD transport uses INSTREAM; no FILDES capability or ClamAV descriptor-passing build option is required. See the [ClamD protocol](https://docs.clamav.net/manual/Usage/ClamdProtocol.html). Do not expose the raw ClamAV socket to third-party apps.

## 7. Service lifecycle and ordering

The former private RPM's service-account definitions, private ClamD/FreshClam units and update timer are retired and are not installed. Fedora owns the scanner/updater identities, package configuration and systemd units. The AureaOS runtime adapter is being integrated into the future broker service; no AureaOS-owned ClamAV daemon or updater unit is part of the current deployment.

The packaged AureaOS-owned units currently:
- use `User=` and `Group=` for the dedicated identities, with only the required supplementary groups;
- set `NoNewPrivileges=yes`, a restrictive `UMask`, private temporary storage and filesystem protections;
- use starting systemd resource ceilings for CPU, memory, tasks and I/O; these are provisional pending real workload measurements;
- expose only the required database, trust, configuration, socket and runtime paths;
- order ClamD after the initial FreshClam oneshot and tmpfiles setup, while allowing ClamD to attempt startup if an update fails and a previous database is present;
- start the updater independently, without granting it access to scanner IPC;
- leave post-update scanner reload/activation to the AureaOS broker/lifecycle layer;
- stop cleanly and preserve the last known-good database on shutdown or failure.

The unit definitions are an initial packaged baseline, not a production approval. CPU, memory, task and I/O ceilings are provisional and must be calibrated against the real scan workload. Before enabling them, verify account/group semantics, actual FreshClam atomic-replacement file modes, SELinux labels, ClamD socket permissions, supported systemd directives and sandbox compatibility on Fedora 45.

## 8. Application permission enforcement

`PermissionBrokerScanAuthorizer` is the production-shaped `ScanAuthorizer` adapter in
`Aurea-Platform/aurea-security/src/clamd/permission_authorizer.rs`. It requires an
injected trusted `ScanPeerApplicationResolver` to map the exact kernel-authenticated
PID/UID/GID tuple to an installed `AuthenticatedApplication` and active session.
The resolver must validate process lifetime, session ownership and unique
application attribution; ambiguity or unavailable identity fails closed.

For both descriptor registration and each scan submission, the adapter:
- resolves the peer again rather than caching an application context;
- requires `ApplicationCapability::SecurityScan` in the trusted installed manifest;
- calls `PermissionBroker::has_active_grant` against authoritative grant storage;
- denies on missing grants, policy denial, identity failure or permission-service failure.

The API now also provides `AuthenticatedUnixCallerResolver`, backed by two
explicit trust interfaces: `UnixPeerSessionProvider` validates the process
instance and maps the peer to exactly one active user session; 
`InstalledUnixApplicationResolver` maps the verified PID/UID/GID/session tuple
to trusted installed-package metadata and manifest capabilities. The private
Shield adapter `UnixPeerScanApplicationResolver` converts only the accepted
socket's `SO_PEERCRED` values into this resolver; invalid PIDs and every
identity/session/metadata failure are denied. The authenticated application
constructor remains private to the API crate.

This closes the missing API-level identity-construction boundary without
introducing a public constructor or trusting IPC payload identity. It does not
yet supply the Fedora-specific session/process/package resolver implementations:
those must validate PID lifetime (including PID reuse), UID/GID consistency,
active-session ownership and unambiguous package/scope attribution using trusted
OS state. The resolver is not yet selected by a daemon composition root. The
current UID allow-list remains development-only and is not a production policy.

The Shield adapter now corroborates the socket PID/UID/GID tuple against
`LinuxProcessIdentityResolver` before invoking the API resolver. The process
snapshot reads `/proc/<pid>/stat`, `status`, then `stat` again; a changed
start-time value, missing process, malformed procfs data or UID/GID mismatch
fails closed. The kernel start-time value is carried into
`UnixPeerCredentials` so the session and installed-application providers can
revalidate the same process instance and defend against PID reuse during their
own lookups. This is a stable procfs snapshot, not a pidfd-backed lifetime pin;
the Fedora service adapter must still prevent PID-reuse races across the
complete session/package resolution transaction.

The broker now has an explicit `ScanTriggerAuthorizer` boundary. Requests
claiming `FirstExecution`, `ExecutableChanged`, `DownloadCompleted` or
`PackageInstalled` are rejected unless a trusted validator is configured and
corroborates the exact peer, object handle and trigger against authoritative
platform state. The default broker constructors have no trigger validator and
therefore fail closed for those priority-elevating triggers. `DenyUnverifiedPreExecutionTriggers` is now available as an explicit fail-closed
policy for a composition that needs a concrete validator before an execution-
intent source exists: it rejects every priority-elevating trigger, while
explicit user requests and intelligence-generation revalidation continue
through their normal grant and resource-budget checks. It is not an execution-
intent validator and must not be mistaken for pre-execution protection. No
client claim can grant itself PreExecution priority. A trusted execution-intent
event source and its integration remain release gates.
## 9. Implementation gates

1. Run `python3 tools/security/configure-fedora-clamd.sh --check` to inspect `/etc/clamd.d/scan.conf`; after reviewing the report, use `sudo python3 tools/security/configure-fedora-clamd.sh --apply` to add only missing required directives. The script refuses conflicting/duplicate active values, TCP listeners, symlink/non-regular configuration files and concurrent edits; it creates a metadata-preserving backup and does not start or enable any service.
2. Verify ClamD socket ownership/mode (`clamscan:virusgroup`, `0660`) on Fedora 45.
3. Complete the persistent broker daemon and service composition; provision a dedicated non-login service identity and private broker runtime directory.
4. Add `SupplementaryGroups=virusgroup` to the broker service and verify that only the broker can connect to ClamD.
5. Integrate AureaOS application identity, capabilities and consent into `ScanAuthorizer`; remove the development UID allow-list from production composition.
6. Add structured audit records and connect scheduling decisions to platform request policy. Weighted priority scheduling, per-class round-robin process fairness, an eight-request per-process in-flight ceiling and a 64-object per-process registration ceiling are implemented; validate under load before release.
7. Harden Unix socket connection establishment with an explicit deadline.
8. Verify Fedora ClamD startup, PING, INSTREAM, cancellation and backpressure on physical Fedora 45 hardware.
9. Add the required SELinux policy/labels and verify systemd sandbox compatibility.
10. Only after these gates pass, enable the scanner through the AureaOS image/service policy. FreshClam remains separately controlled by Fedora.


The former AureaOS-owned ClamD/FreshClam units and private RPM are retired. Fedora's packages are installed on the development host, but the scanner configuration is not yet provisioned for Aurea Shield and the broker daemon/service composition is incomplete. No production scanning/update path is claimed to exist.


## 10. Private broker socket transport

The trusted IPC transport is implemented in `Aurea-Platform/aurea-security/src/ipc/server.rs`.

- The broker binds a Unix stream socket and sets its mode to `0660`. Its future systemd service must create and own a dedicated private runtime directory with explicit group/traversal policy; the retired private-RPM `_aurea-shield-ipc` identity must not be assumed to exist.
- Every accepted connection obtains PID, UID and GID from kernel `SO_PEERCRED`. No identity field exists in the wire protocol.
- The server caps concurrent connection workers at 32 and applies bounded read/write timeouts.
- Registration frames carry no pathname or payload. The client transfers exactly one already-open descriptor using `SCM_RIGHTS`, preceded by a dedicated marker byte. The server rejects truncated ancillary data and closes every received descriptor on malformed frames.
- The registry independently verifies that the descriptor is read-only and references a regular file, then binds the resulting opaque handle to the exact peer credentials. It enforces both a global 4096-object ceiling and a 64-object per-process quota to prevent one client from exhausting the entire table.
- Scan requests carry only an opaque handle, trigger and work class. Resource budgets and request identifiers are selected by the trusted broker.
- Responses distinguish clean, threat and incomplete results; incomplete outcomes are never converted into clean.
- A client keeps registration, scan and explicit revocation on one authenticated stream. The server tracks handles created by that connection and revokes only those handles when the session ends, including abnormal EOF or protocol/I/O failure. Concurrent sessions from the same PID are not invalidated when one session closes.
- Explicit revocation removes the handle from the session cleanup set, avoiding duplicate cleanup.

The socket server and private client are now connected at the protocol level, including session-scoped descriptor cleanup. They remain library components: no daemon entry point or broker systemd unit exists yet. The production composition still needs the approved storage backend, settings/controller, coordinator, object registry, broker policy, systemd lifecycle adapter, signal handling and integration of the listener's bounded active-session shutdown into the systemd service lifecycle. The current ClamD systemd adapter is not yet wired to this server. The server now tracks active stream clones, shuts them down on listener exit/error and waits up to ten seconds for connection workers to release session handles.


## 11. Application scan contract and private client adapter

`Aurea-APIs/aurea-desktop-api/src/security/scan_service.rs` defines the engine-independent `ShieldScanService` trait and `ShieldScanOutcome` result. An integration supplies a borrowed read-only file descriptor, trigger and work class; no ClamAV protocol or path is exposed by this API.

`Aurea-Platform/aurea-security/src/ipc/client.rs` implements this contract with `ShieldIpcClient`. The client connects to `/run/aurea-shield/broker/broker.sock`, registers a descriptor using SCM_RIGHTS, submits an opaque handle, decodes clean/threat/incomplete results, and attempts revocation even when scanning fails. Received descriptors are marked close-on-exec, and descriptor transfer suppresses SIGPIPE. Every reply has a bounded length and is checked before decoding.

**Access boundary:** the client is a trusted platform adapter, not an unrestricted public socket for arbitrary applications. The broker socket is intended to be restricted to the broker's authorized service identities. A desktop-facing service must perform AureaOS application identity, capability and consent checks before forwarding a scan request. The client adapter itself is transport-only and must not be handed directly to untrusted application code. The present UID allow-list is not sufficient production authorization.

**Remaining hardening:** add a complete daemon entry point and systemd service, policy authorization at descriptor registration, protocol-level deadline semantics, production capability/consent authorization in place of the current UID allow-list, and integration of the listener shutdown into the broker service lifecycle. The listener tracks active connection streams, interrupts them on every exit path and waits up to a bounded drain deadline for session cleanup. Active scans now periodically probe their owning IPC stream; EOF or unexpected client traffic requests cancellation through the scan ticket, and the worker is allowed to observe cancellation before the session is torn down. Session-scoped handle cleanup is implemented in the server and registry. Client-disconnect cancellation is now wired from the IPC server into the coordinator; cancellation remains cooperative and depends on the ClamD client reaching a bounded cancellation check. The dedicated broker runtime directory is owned by the broker identity and grants traversal/connect access through the restricted IPC group; ClamD retains its separate scanner-owned runtime directory. Build and runtime verification on Fedora 45 are pending.

**Storage dependency gate:** the daemon must not invent a private settings file or claim durable preferences. Aurea Storage currently provides backend-neutral contracts only. The approved target is redb, but the architecture decision explicitly prohibits adding it as a production dependency until its upstream release and AureaOS validation gates are satisfied. Therefore the persistent daemon composition remains blocked on that approved backend; no temporary database or second persistence subsystem is to be introduced.

The Linux session adapter now includes
`LogindUnixPeerSessionProvider` in
`Aurea-Platform/aurea-security/src/linux/logind_session.rs`. It obtains the
session exclusively through the system-bus
`org.freedesktop.login1.Manager.GetSessionByPID` call, then verifies the
session's logind-owned `User`, `Active`, `Remote` and `Class` properties.
Only an active, local session of class `user` whose UID matches the kernel
peer credentials is accepted. The session ID is read from the logind session
object; no IPC field can select it. The adapter brackets the D-Bus lookup with
procfs process-instance checks and requires the original PID, effective UID,
effective GID and start-time value to remain consistent. This reduces PID
reuse exposure but is not a pidfd lifetime pin. The provider is now exported
for the trusted service composition; the installed-package resolver and final
daemon composition root are still required before production authorization
can be enabled. Blocking system-bus calls must execute on a dedicated Shield
worker, never on a compositor or UI event loop.

The Linux application-attribution layer now includes
`LinuxInstalledUnixApplicationResolver` in
`Aurea-Platform/aurea-security/src/linux/installed_application.rs`. It
obtains the executable identity from `/proc/<pid>/exe`, rejects missing,
non-absolute, oversized and deleted executable targets, and brackets the
catalog lookup with the same PID/UID/GID/start-time verification used by the
session adapter. It accepts exactly one matching installed application record;
zero matches and multiple matches are denied.

The resolver deliberately delegates package ownership and manifest loading to
the `TrustedInstalledApplicationCatalog` interface. That catalog is required
to read root-owned, non-user-writable installer/package metadata, validate the
Aurea application manifest and return declared capabilities only from that
trusted record. Desktop-file names, process arguments and client-provided
application IDs are not identity evidence. A concrete Fedora RPM/Flatpak
catalog backend and its authoritative manifest installation format have not
yet been implemented; until then the resolver cannot be used as a production
identity source. The executable-path check is an attribution input, not a
cryptographic proof of package ownership, and process lifetime is still
bracketed by procfs snapshots rather than pinned with pidfd.


## 12. Trusted installed-application catalog: Fedora implementation gate

The current `TrustedInstalledApplicationCatalog` is an interface only. Do
not ship a permissive filesystem catalog or infer package ownership from an
executable pathname. The Fedora implementation remains blocked until the
installer/package metadata contract is approved and its provenance can be
verified.

The Flatpak attribution core now lives in
`Aurea-Platform/aurea-security/src/linux/flatpak_deployment.rs`:

- `parse_flatpak_application_metadata` parses the deployed Flatpak INI
  metadata with bounded input/line/key/value sizes and rejects duplicate
  groups, duplicate keys, malformed fields and invalid application IDs.
  It requires the `[Application]` name and runtime, while correctly treating
  SDK and command as optional fields in accordance with the current Flatpak
  metadata specification. Flatpak documents this metadata as an INI file in
  the top-level deployment directory; the parser does not treat it as
  provenance by itself.
- `TrustedFlatpakDeploymentSource` is the explicit boundary for a privileged
  installation adapter. It must enumerate only deployment records whose
  directory chain, metadata file, ownership, permissions and installation
  origin have been independently verified, and it must independently verify
  that the process's `/app` mount is backed by the exact deployment.
  The interface rejects a pathname-only mount-root comparison. No permissive
  std::fs path scanner is supplied.
- `verify_flatpak_deployment` correlates the deployment record with the
  process UID/session, executable path inside the sandbox's `/app` tree and
  a verified active systemd unit. It deliberately does not compare the
  mountinfo `root` field with a host pathname: Linux defines that field as
  the root within the mounted filesystem, not the source's absolute path.
  The trusted deployment source must implement
  `verifies_application_mount` and corroborate the `/app` mount against the
  exact deployment using trusted mount and OSTree/filesystem evidence.
  Missing or ambiguous corroboration denies attribution.
- A descriptor-based system deployment metadata reader now lives in
  `Aurea-Platform/aurea-security/src/linux/flatpak_filesystem.rs`.
  It accepts an already-open deployment directory descriptor, verifies the
  directory is root-owned and not group/world writable, opens only the fixed
  `metadata` leaf with `openat(O_NOFOLLOW | O_NONBLOCK)`, and validates the
  opened inode as a bounded root-owned regular file with one link before
  parsing it. Metadata bytes are read through the opened descriptor, not by
  reopening a pathname. The same pinned deployment descriptor can open its
  fixed `files` child with `openat(O_DIRECTORY | O_NOFOLLOW)`; that child is
  independently checked for root ownership and safe mode. The
  `SystemFlatpakDeployment` snapshot owns both descriptors and parsed
  metadata, so the deployment and its files tree remain pinned to the same
  opened directory object. This reader deliberately does not resolve Flatpak's
  mutable `active` symlink: the future libostree adapter must supply a
  descriptor for the actual deployment checkout after verifying the
  deployment chain. User-scoped installations are not accepted by this
  system-only reader.
- OSTree provenance is now an explicit authorization gate. The new
  `flatpak_ostree.rs` adapter uses the official `ostree` Rust bindings
  (0.20) over system libostree. It opens the fixed system repository beneath
  `/var/lib/flatpak` through pinned directory descriptors, then calls
  `verify_commit_for_remote` for the exact checksum and trusted remote.
  The new `flatpak_installation.rs` helper anchors traversal at an opened
  filesystem root and walks `var/lib/flatpak/app/{app-id}/{arch}/{branch}`
  exclusively with descriptor-relative `openat(O_NOFOLLOW | O_DIRECTORY)`.
  Each directory is checked for root ownership and group/world
  non-writability. The returned branch descriptor can be passed directly to
  the active-checkout resolver; no application-controlled path is accepted.
  It accepts only the explicitly supplied full GPG fingerprint and rejects
  missing, invalid, expired or revoked signatures/keys. The resulting
  `VerifiedFlatpakCommitSignature` is still checked against the non-empty
  `FlatpakOriginPolicy`; caller-supplied origin strings are not evidence.
  This first adapter supports OSTree GPG verification only. Ed25519/sign-api
  verification remains fail-closed and is not implemented.
- `resolve_active_system_flatpak_deployment` now reads the `active` symlink
  relative to an already-open app/architecture/branch directory. It accepts
  only a single relative target whose complete basename is the expected
  64-character commit checksum, opens that sibling with
  `openat(O_NOFOLLOW | O_DIRECTORY)`, pins its deployment and `files`
  descriptors, and returns the snapshot together with signature evidence for
  that same checksum. Absolute, nested, suffixed or mismatching targets are rejected. The new
  descriptor-relative system-installation traversal supplies a root-owned,
  non-writable parent branch descriptor. Dynamic discovery of installed refs
  and correlation of the selected app/arch/branch with the process's Flatpak
  metadata remain to be implemented; user installations are deliberately
  outside this system-installation adapter.
- The process mount correlation path rejects duplicate mount IDs and
  ambiguous stacked mounts at `/app`. The stronger
  `VerifiedSystemFlatpakDeployment::matches_process_application_mount`
  opens `/proc/PID/root` and its `app` child as descriptors, then compares
  the process-visible directory's device and inode with the pinned deployment
  `files` descriptor. It also checks the kernel mount device numbers, rereads
  bounded `/proc/PID/mountinfo` to ensure the unique `/app` record did not
  change, and brackets the operation with process start-time, UID/GID and
  mount-namespace checks. This is a point-in-time proof; it must be repeated
  immediately before security-sensitive attribution. PIDFD-based lifetime
  pinning and a concrete production `TrustedFlatpakDeploymentSource` remain
  separate integration work.
- `FlatpakInstalledApplicationCatalog` adapts a trusted deployment source
  to `TrustedInstalledApplicationCatalog`. It returns the verified Flatpak
  application ID with an empty capability declaration. Flatpak metadata does
  not grant AureaOS capabilities; those require a separate trusted AureaOS
  installation manifest and the normal PermissionBroker grant check.

This is still not a complete Fedora Flatpak provenance backend. The
concrete libostree verifier now produces GPG signature evidence, and the
active-checkout resolver binds a strictly validated sibling deployment
directory to that exact checksum. The resolver intentionally rejects
non-canonical active targets rather than guessing at suffixes or nested paths.
Descriptor-safe traversal of the standard system app/architecture/branch
directory is now implemented. Dynamic installed-ref discovery and correlation,
a concrete `TrustedFlatpakDeploymentSource`, OSTree ref-to-deployment
correlation, Ed25519/sign-api verification and the user-installation backend
remain missing. The crate requires the Fedora `ostree-devel` development package at
build time and `ostree-libs` at runtime. Because libostree is LGPL-2.1-or-later,
the distribution must preserve the user's ability to replace the shared
library and comply with the applicable LGPL relinking/source obligations.
Until the full provenance chain is implemented and reviewed on Fedora 45,
this catalog must not be enabled for production authorization.

The catalog design must satisfy all of the following:

- **One canonical manifest contract.** Define a versioned, machine-readable
  installation manifest based on `ApplicationManifest`. Specify its exact
  schema, encoding, size/depth limits, compatibility behavior and canonical
  installation location. Parsing must reject unknown security-critical
  fields, duplicate keys, invalid identifiers, duplicate capabilities and
  unsupported API versions. The existing Rust type and its validation method
  are the semantic starting point; they do not yet define an on-disk format.
- **Package provenance, not file appearance.** For RPM applications, establish
  package ownership through a trusted RPM database/library integration and
  verify the installed package's signature/provenance policy. Do not invoke
  `rpm -qf` through a shell as an authorization primitive, and do not treat
  root ownership or a non-writable mode alone as proof that a package is
  approved. Files not owned by an approved package must be rejected.
- **Flatpak provenance.** Resolve the application ID and deployment from
  Flatpak's trusted installation metadata and the live process's authoritative
  scope/cgroup and mount context. A path under a directory named
  `flatpak`, a desktop-file ID, or a process argument is not sufficient.
  User installations must be tied to the same UID and active logind session.
  No external Flatpak remote is authorized by this design; the current image
  has no third-party application remote configured.
- **Manifest-to-executable binding.** The trusted installer must bind every
  declared executable to its package/deployment record. Reject path aliases,
  symlink escapes, deleted executables, ambiguous package ownership and
  executable paths that are not part of the verified installation. Do not
  grant every executable in a package the same application identity unless
  the manifest explicitly defines that relationship.
- **Filesystem hardening.** Open metadata without following symlinks, require
  regular files, enforce bounded sizes, validate owner/group/mode and every
  parent directory, and avoid time-of-check/time-of-use gaps. Prefer
  descriptor-relative traversal with `openat2` constraints where available.
  Treat RPM database and Flatpak deployment metadata as mutable privileged
  state and handle database locks/transaction windows explicitly.
- **Process attribution evidence.** The Linux resolver now supplies a
  bounded `LinuxProcessApplicationEvidence` snapshot to the trusted catalog:
  executable target from `/proc/PID/exe`, PID/UID/GID/start time,
  `/proc/PID/cgroup` membership, candidate `.scope`/`.service` unit
  components parsed from cgroup paths, a bounded raw snapshot of
  `/proc/PID/mountinfo`, and mount-namespace inode from
  `/proc/PID/ns/mnt`. The mountinfo snapshot is limited to 64 KiB, validated
  for record structure and control characters, and re-collected after catalog
  lookup as part of the evidence equality check. Candidate unit names are
  hints only; the catalog must corroborate the exact unit's `ControlGroup`
  and active state through the systemd manager before using it for attribution. The new
  `SystemdCgroupUnitResolver` performs this read-only D-Bus corroboration and
  returns only active units whose systemd-owned cgroup contains the process's
  reported cgroup path. The installed-application resolver can now pass
  these verified units into the trusted catalog through an explicit
  `verified_systemd_units` argument; the default constructor supplies no
  systemd resolver, while `new_with_systemd_resolver` enables the corroborated
  path and fails closed if systemd lookup fails. The catalog still must
  correlate the verified scope, parsed mountinfo records, deployment metadata,
  mount namespace and executable ownership using authoritative system state.
  A strict `parse_linux_mountinfo` parser validates the kernel record layout,
  numeric mount identifiers, major/minor device numbers, absolute root and
  mountpoint fields, and octal path escapes. Parsed mount data is descriptive
  evidence only and does not establish Flatpak provenance. The resolver re-collects and compares process evidence after
  catalog lookup and rejects changes. This is kernel-derived evidence, never
  IPC input; it is not itself proof of Flatpak ownership.
  Procfs snapshots reduce attribution races but do not pin process lifetime;
  pidfd-backed lifetime pinning remains an outstanding hardening item.
- **Fail closed.** Missing metadata, unsupported manifest version, invalid
  signature/provenance, concurrent package transaction, ambiguous ownership,
  unavailable cgroup/session evidence or parser failure must return an
  identity-resolution denial. Never fall back to process name, desktop entry,
  UID allow-list or client-supplied application ID.
- **Capability semantics.** The manifest contributes declared capabilities
  only. A declaration is not a grant. `PermissionBroker::has_active_grant`
  must still authorize each scan operation against current grant state.

Implementation order:

1. Approve the manifest file format and installation contract.
2. Define installer ownership and provenance rules for AureaOS RPM packages.
3. Extend process evidence before adding Flatpak attribution. The Linux snapshot now includes bounded `/proc/PID/mountinfo` contents (64 KiB maximum) in addition to the mount-namespace inode. A strict parser exposes mount records to the catalog, and the resolver can inject systemd-corroborated units; neither mount records nor unit names alone prove Flatpak provenance.
4. Implement a read-only catalog adapter with bounded parsing and
   descriptor-based filesystem access.
5. Connect the adapter to the authenticated Unix caller resolver and the
   service composition root.
6. Only after Fedora 45 runtime verification, remove the development-only
   UID admission path from the production composition.

Until these gates are met, `LinuxInstalledUnixApplicationResolver` remains a
fail-closed integration seam and must not be presented as production
application authentication.


The canonical version-1 JSON installation manifest contract is now specified in [AureaOS Application Installation Manifest](AUREAOS-APPLICATION-INSTALL-MANIFEST.md). This is a format and trust-boundary decision only: the parser, installer integration, RPM native database adapter, signer verification and durable provenance ledger remain unimplemented. The manifest declares exact executable paths and capabilities, but declarations never grant permissions. Runtime identity remains fail-closed until package provenance and executable ownership are verified together.
