<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — ClamAV runtime integration

- Status: Fedora 45 packaged ClamAV 1.4.7 is the selected host engine. The earlier isolated ClamAV 1.5.5 RPM path is retired. The Rust client is being migrated to bounded INSTREAM because Fedora's packaged daemon does not provide the required FILDES descriptor-passing capability. Typed scan request/result contracts, a bounded in-memory object registry and a fixed-size scan worker pool are implemented. The scan coordinator now has an admission gate: it can reject new submissions, account for queued plus active work, wait for a bounded drain period and reopen admission only after outstanding work reaches zero. A drain timeout deliberately leaves admission closed so the caller cannot safely stop ClamD underneath active requests. A native systemd D-Bus adapter now manages the packaged ClamD and FreshClam units without shell commands, and requires a bounded ClamD PING before reopening scan admission. A versioned, bounded broker wire protocol (version 2) and trusted scan-broker facade are now implemented. The wire protocol carries the scan trigger but not a caller-selected work class; the broker derives scheduling priority. Production authorization must validate trigger semantics against trusted application identity and capabilities; a client-supplied trigger is not itself proof of execution context. The facade accepts only kernel-authenticated peer identities and received read-only descriptors, creates request IDs and applies broker-owned resource budgets; clients cannot submit paths, identities or budgets. Object revocation is restricted to the registering peer. The Unix socket listener/SCM_RIGHTS transport, production capability-based authorization, service composition/wiring and packaged-daemon verification remain outstanding.
- Date: 2026-12-11.
- Platform target: AureaOS Roma, Fedora Linux 45.
- Engine: Fedora-packaged ClamAV 1.4.7; AureaOS does not replace Fedora binaries or libraries.
- Parent: [Aurea Shield — Active Defense](AUREA-SHIELD-ACTIVE-DEFENSE.md).
- Related: [Threat Intelligence Store](AUREA-SHIELD-THREAT-INTELLIGENCE.md).

## 1A. Resource-aware operation

ClamD remains a shared, long-lived scanning service; applications submit bounded requests through the Aurea Shield broker and never start a scanner per file. The broker owns bounded admission, worker concurrency, cancellation and overload behavior. ClamAV's own daemon limits and systemd/cgroup service limits provide additional hard ceilings. The coordinator's pause-and-drain gate is the required first step before stopping the scanner; a timeout must leave the daemon running and protection state degraded until outstanding work is resolved. The coordinator also caps queued plus active requests at eight per authenticated process (PID/UID/GID), independently of the global bounded queue; the separate object registry retains its 64-object per-process and 4096-object global limits. Its bounded scheduler uses broker-derived classes with a weighted service cycle (three PreExecution slots, two OnDemand slots and one BackgroundRevalidation slot) and round-robin process rotation within each class. The private IPC protocol carries the semantic trigger only; the broker derives the work class, so callers cannot directly submit a work-class value. The trigger remains request input and must be validated against trusted application identity/capability policy before production activation; the current UID allow-list is not sufficient to authenticate trigger semantics.

The user-facing protection preference is defined by `ShieldProtectionSettings`: new installations default to enabled with the Balanced profile. Essential, Balanced and Advanced tune Aurea Shield-owned background work and scan scheduling only. Disabling the additional layer must not disable SELinux, Unix permissions, systemd sandboxing, seccomp or other Fedora/Linux baseline controls. Preference persistence and safe service lifecycle transitions are platform-service work; the Settings UI must not claim protection is active until required services report healthy. The current integration starts Fedora's `clamd@scan.service` only when needed, waits for its active state and requires a successful ClamD PING before reopening scan admission. Fedora's FreshClam service is independent and is never started or stopped by Shield.

Profile resource values are intentionally not hard-coded yet. CPU, memory, I/O and latency budgets require measurement on supported hardware before being made contractual.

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

## 2. Package boundary — verified

The former `aurea-shield-clamav` private RPM design is retired. The current deployment uses Fedora-owned files and services:

- Daemon: `/usr/sbin/clamd`.
- Scanner unit: `clamd@scan.service`.
- FreshClam unit: `clamav-freshclam.service` (Fedora-managed, independent).
- Configuration: `/etc/clamd.d/scan.conf` and `/etc/freshclam.conf`.
- Database: `/var/lib/clamav/`.
- Scanner socket: `/run/clamd.scan/clamd.sock`.

Release 5 was built successfully and inspected without installing it on the development host. Release 6 added managed configurations, sysusers and tmpfiles metadata. Release 9 adds hardened service units and a periodic updater timer; its RPM build and payload inspection are pending. The previously inspected Release 5 payload contained the private binaries, versioned shared libraries, upstream sample configurations and `clamav.crt`. It does not install upstream systemd units, global command names, development headers, static archives or pkg-config metadata. Private ClamAV SONAMEs are not advertised as system-wide RPM capabilities.

The extracted Release 5 runtime was exercised without installation: `clamscan`, `sigtool` and `clamconf` reported version 1.5.5. `freshclam` and `clamd` were not started because managed configuration and service lifecycle were not yet provisioned. A complete `readelf`/RUNPATH and shared-library-closure inspection remains a release gate; do not infer it from version output alone.

The current RUNPATH is `$ORIGIN/../lib64` for both executables and libraries. It works; for libraries already in `lib64` it is redundant. A future packaging cleanup may set `$ORIGIN` on those library objects while retaining `$ORIGIN/../lib64` for executables.

## 3. Process identities and data permissions

Do not run either process as root.

The implemented `sysusers.d` definitions use dynamically allocated, non-login identities:

- `_aurea-shield-update`: FreshClam identity. May write and replace database files; cannot access scanner IPC or unrelated user data.
- `_aurea-shield-scan`: ClamD identity. May read the database and trust anchor; cannot modify the database.
- `_aurea-shield-broker`: Aurea Shield broker identity; no database membership.
- `_aurea-shield-db`: shared read group for the database. The updater is the writer; the scanner is a read-only member.
- `_aurea-shield-ipc`: restricted local IPC group shared by scanner and broker. Ordinary desktop applications and user sessions are not members.

The exact UID/GID allocation is dynamic through systemd's system-user mechanism; numeric IDs are never hard-coded. The RPM now ships `aurea-shield.sysusers.conf` and `aurea-shield.tmpfiles.conf` as `/usr/lib/sysusers.d/aurea-shield.conf` and `/usr/lib/tmpfiles.d/aurea-shield.conf`, respectively. The build script stages these files as RPM sources.

Database directory target, now expressed in tmpfiles metadata:
- Owner: `_aurea-shield-update`.
- Group: `_aurea-shield-db`.
- Directory mode: `2750` (setgid; updater write access; scanner group read/traverse; no access for other users).
- Files: updater-owned, group-readable, not group-writable by the scanner.
- FreshClam service `UMask`: `0027`; actual atomic replacement behavior still requires verification.

The runtime socket directory is created as `/run/aurea-shield`, owner `_aurea-shield-scan`, group `_aurea-shield-ipc`, mode `2710`. The scanner can create the socket; the broker can traverse the directory and connect to a socket whose group/mode are set explicitly.

The trust anchor and configuration remain root-owned and non-writable by either service identity. The trust directory is readable by both services. Do not copy the ClamAV trust anchor into the general operating-system CA store.

Before enabling the packaged units, verify Fedora 45 `sysusers.d` and `tmpfiles.d` behavior and test actual file modes produced by FreshClam. Do not assume the updater preserves group ownership or permissions during atomic replacement.

## 4. Configuration policy

The Fedora profile uses the system database at `/var/lib/clamav` and the Fedora scanner socket at `/run/clamd.scan/clamd.sock`. The 1.5.5-only `CVDCertsDirectory` and `FIPSCryptoHashLimits` settings are not carried forward as active 1.4.7 configuration. Do not claim detached `.sign` verification is enforced by the Fedora 1.4.7 host engine without a separate version-specific verification.

FreshClam policy, expressed in the packaged configuration and timer:
- use the official `database.clamav.net` mirror;
- run in foreground under the dedicated updater identity;
- run as a one-shot update operation; the AureaOS systemd timer schedules checks every two hours with a randomized delay;
- do not configure arbitrary update hooks or shell commands;
- do not enable daemon self-management outside the AureaOS service lifecycle;
- preserve the active database when verification or update fails.

ClamD policy, expressed in the packaged configuration:
- local Unix socket only; no TCP listener;
- socket `/run/clamd.scan/clamd.sock`, group `virusgroup`, mode `0660`;
- run in foreground under the scanner identity;
- read the shared database and trust anchor but never write them;
- bounded scan size, recursion, archive and resource limits, aligned with the Rust scan budget;
- no direct authority to quarantine, delete files, kill processes or trigger Lockdown.

The configuration files must be explicit, minimal and root-owned. Do not ship an enabled `Example` directive. Do not place secrets in either file.

## 5. Detached-signature enforcement

The accepted CVD policy requires the version-matched detached signature file and the locally provisioned certificate trust anchor. The exact upstream ClamAV 1.5.5 option is `FIPSCryptoHashLimits yes` in both daemon/updater configurations. The command-line equivalents are `--fips-limits` for ClamScan and Sigtool; a direct libclamav engine must set `CL_ENGINE_FIPS_LIMITS = 1`.

The exact downloaded official `daily`, `main` and `bytecode` CVD artifacts and their matching `.sign` files were independently verified with ClamAV 1.5.5 `sigtool --verify` and the isolated upstream certificate directory. Each reported signer `ClamAV_datafiles_release` and returned success. This proves verification of those specific artifacts; it does not settle signer-chain details, PKCS#7 content-signature algorithms, upstream root rotation or revocation procedures.

Failure behavior:
- missing `.sign`, invalid signature, unknown signer, invalid trust store or verification error: reject candidate;
- never downgrade to legacy embedded-header verification;
- never replace the active database on failed verification;
- preserve the last verified database and report degraded update health;
- audit bounded metadata only; do not log file contents or sensitive paths.

## 6. IPC and application boundary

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

The broker must not trust a pathname supplied by an untrusted client without resolving it under the platform's file-access policy. The initial private client lives in `Aurea-Platform/aurea-security/src/clamd/`. `ScanObjectRegistry` stores only already-open read-only regular-file descriptors, assigns random opaque handles, binds them to the exact registering kernel peer identity (PID/UID/GID), supports revocation and caps its table at 4096 entries globally and 64 handles per authenticated process. It never accepts a path. `ScanPeerIdentity::from_unix_stream` reads Linux `SO_PEERCRED`; the trusted IPC server must use it on the accepted client socket and must never trust UID/PID fields from a request payload. `ScanUidAllowList` provides a minimal UID admission policy; production integration must replace or wrap it with AureaOS capability, application identity and consent policy. `ScanCoordinator` uses a fixed worker pool and bounded queue, rejects overload immediately, and provides cooperative cancellation while waiting for ClamD replies. The ClamD client rejects writable and `O_PATH` descriptors, non-regular files and files above the request size budget, streams bounded file bytes using ClamD `INSTREAM`, connects only to `/run/clamd.scan/clamd.sock`, bounds reply size and maps daemon replies into `ScanVerdict`. The transport never sends a filesystem path and has no path-based fallback. It compares device, inode, size, modification time and change time before and after scanning; any detected metadata change yields `ObjectChangedDuringScan` rather than a clean verdict. Connection establishment remains blocking; CPU, memory and I/O ceilings are not yet enforced per individual request and remain global daemon/systemd controls. ClamAV documents that `FILDES` is supported only over Unix/local sockets and requires descriptor-passing support in the build. The RPM build script now fails unless the generated `clamav-config.h` contains `HAVE_FD_PASSING 1`. There is no path-based fallback. See the [ClamD protocol](https://docs.clamav.net/manual/Usage/ClamdProtocol.html). Do not expose the raw ClamAV socket to third-party apps.

## 7. Service lifecycle and ordering

The RPM now ships service account definitions, directory metadata, managed ClamD/FreshClam configuration, and AureaOS-owned ClamD/FreshClam service units plus an update timer. The units are packaged but are not enabled automatically; no daemon has been started. The technology-independent `ScanRequest`, `ScanResult` and `ScanVerdict` contracts are consumed by the initial private ClamD client, but the client is not yet integrated into a long-running broker service.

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
therefore fail closed for those priority-elevating triggers. No client claim can
grant itself PreExecution priority. A concrete execution-intent event source
and its integration into the service composition remain release gates.
## 9. Implementation gates

1. Build and inspect RPM Release 9 with the service units included.
2. Validate actual FreshClam file creation and atomic replacement permissions under the intended UMask; adjust with a safe post-update ownership/permission strategy if necessary.
3. Verify ClamD local socket ownership and access from the broker identity only.
4. Complete ELF RUNPATH and shared-library-closure inspection.
5. Verify the unit directives and sandbox compatibility on Fedora 45.
6. Add SELinux policy/labels and connect unit activation to AureaOS lifecycle control.
7. Complete the persistent broker daemon and systemd service; integrate AureaOS application identity, capabilities and consent into `ScanAuthorizer`.
8. Add structured audit records and connect scheduling decisions to the platform's request policy. Weighted priority scheduling, per-class round-robin process fairness, an eight-request per-process in-flight ceiling and a 64-object per-process registration ceiling are implemented; validate their behavior under load before release.
9. Harden connection establishment with a deadline and enforce a bounded connection-establishment deadline.
10. Build Release 9 and verify `HAVE_FD_PASSING 1`; exercise FILDES against the packaged daemon, then validate cancellation and backpressure under load.
11. Only then enable services in the KIWI image profile.


The service units are packaged but not enabled, no RPM has been installed on the host, and no production scanning/update path is claimed to exist.


## 11. Private broker socket transport

The trusted IPC transport is implemented in `Aurea-Platform/aurea-security/src/ipc/server.rs`.

- The broker binds a Unix stream socket and sets its mode to `0660`; the parent runtime directory is expected to be pre-created by systemd-tmpfiles with the restricted `_aurea-shield-ipc` group.
- Every accepted connection obtains PID, UID and GID from kernel `SO_PEERCRED`. No identity field exists in the wire protocol.
- The server caps concurrent connection workers at 32 and applies bounded read/write timeouts.
- Registration frames carry no pathname or payload. The client transfers exactly one already-open descriptor using `SCM_RIGHTS`, preceded by a dedicated marker byte. The server rejects truncated ancillary data and closes every received descriptor on malformed frames.
- The registry independently verifies that the descriptor is read-only and references a regular file, then binds the resulting opaque handle to the exact peer credentials. It enforces both a global 4096-object ceiling and a 64-object per-process quota to prevent one client from exhausting the entire table.
- Scan requests carry only an opaque handle, trigger and work class. Resource budgets and request identifiers are selected by the trusted broker.
- Responses distinguish clean, threat and incomplete results; incomplete outcomes are never converted into clean.
- A client keeps registration, scan and explicit revocation on one authenticated stream. The server tracks handles created by that connection and revokes only those handles when the session ends, including abnormal EOF or protocol/I/O failure. Concurrent sessions from the same PID are not invalidated when one session closes.
- Explicit revocation removes the handle from the session cleanup set, avoiding duplicate cleanup.

The socket server and private client are now connected at the protocol level, including session-scoped descriptor cleanup. They remain library components: no daemon entry point or broker systemd unit exists yet. The production composition still needs the approved storage backend, settings/controller, coordinator, object registry, broker policy, systemd lifecycle adapter, signal handling and integration of the listener's bounded active-session shutdown into the systemd service lifecycle. The current ClamD systemd adapter is not yet wired to this server. The server now tracks active stream clones, shuts them down on listener exit/error and waits up to ten seconds for connection workers to release session handles.


## 12. Application scan contract and private client adapter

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


## 13. Trusted installed-application catalog: Fedora implementation gate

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
