<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — ClamAV runtime integration

- Status: runtime package built and inspected; service integration design approved; no service is installed or enabled.
- Date: 2026-12-11.
- Platform target: AureaOS Roma, Fedora Linux 45.
- Engine: upstream ClamAV 1.5.5, isolated under a versioned libexec prefix.
- Parent: [Aurea Shield — Active Defense](AUREA-SHIELD-ACTIVE-DEFENSE.md).
- Related: [Threat Intelligence Store](AUREA-SHIELD-THREAT-INTELLIGENCE.md).

## 1. Scope and ownership

ClamAV 1.5.5 is the selected file-scanning engine for the first Aurea Shield runtime. It is an upstream native engine, not a Rust implementation and not a replacement for AureaOS security policy.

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

The RPM is named `aurea-shield-clamav`, versioned independently and installs the private runtime below:

- Executables: `/usr/libexec/aureaos/clamav/1.5.5/bin/` and `sbin/`.
- Shared libraries: `/usr/libexec/aureaos/clamav/1.5.5/lib64/`.
- Configuration: `/etc/aurea-shield/clamav/`.
- CVD trust anchor: `/usr/share/aurea-shield/clamav/certs/`.
- Database: `/var/lib/aurea-shield/clamav/`.

Release 5 was built successfully and inspected without installing it on the development host. The RPM file list contains the private binaries, versioned shared libraries, sample configuration files and upstream `clamav.crt`. It does not install upstream systemd units, global command names, development headers, static archives or pkg-config metadata. Private ClamAV SONAMEs are not advertised as system-wide RPM capabilities.

ELF inspection of the extracted RPM confirmed that all packaged executables resolve the private ClamAV libraries through their RUNPATH and that `ldd` reported no missing dependencies. `clamscan`, `sigtool` and `clamconf` reported version 1.5.5. `freshclam` and `clamd` loaded but refused to start because their final configuration files are not yet provisioned. This is expected at this stage.

The current RUNPATH is `$ORIGIN/../lib64` for both executables and libraries. It works; for libraries already in `lib64` it is redundant. A future packaging cleanup may set `$ORIGIN` on those library objects while retaining `$ORIGIN/../lib64` for executables.

## 3. Process identities and data permissions

Do not run either process as root.

The intended least-privilege split is:

- `aurea-shield-update`: FreshClam identity. May write and replace database files; cannot access scanner IPC or unrelated user data.
- `aurea-shield-scan`: ClamD identity. May read the database and trust anchor; cannot modify the database.
- `aurea-shield-db`: shared read group for the database. The updater is the writer; the scanner is a read-only member.
- `aurea-shield-ipc`: restricted local IPC access for the Aurea Shield broker only. Ordinary desktop applications and user sessions are not members.

The exact UID/GID allocation is dynamic through Fedora's system-user mechanism; never hard-code numeric IDs. The account definitions must be shipped through `sysusers.d` and the directory lifecycle through `tmpfiles.d`, not ad-hoc shell commands in RPM scriptlets.

Database directory target:
- Owner: `aurea-shield-update`.
- Group: `aurea-shield-db`.
- Directory mode: setgid and group-readable/writable for updater operations; no access for other users.
- Files: updater-owned, group-readable, not group-writable by the scanner.
- Service `UMask`: `0027`, subject to confirming FreshClam's actual file-creation and replacement behavior.

The trust anchor and configuration remain root-owned and non-writable by either service identity. The trust directory is readable by both services. Do not copy the ClamAV trust anchor into the general operating-system CA store.

Before committing account and tmpfiles definitions, verify the Fedora 45 `sysusers.d` and `tmpfiles.d` syntax and test actual file modes produced by FreshClam. Do not assume the updater preserves group ownership or permissions during atomic replacement.

## 4. Configuration policy

The final `clamd.conf` and `freshclam.conf` must use identical values for:

```ini
DatabaseDirectory /var/lib/aurea-shield/clamav
CVDCertsDirectory /usr/share/aurea-shield/clamav/certs
FIPSCryptoHashLimits yes
```

These settings are required in both configurations. Upstream ClamAV 1.5.5 documents that FIPS-like limits require detached `.sign` files for CVD authenticity and disable MD5/SHA-1 for cryptographic trust decisions. This is not a claim that every MD5/SHA-1 calculation is removed from every internal format.

FreshClam policy:
- use the official `database.clamav.net` mirror;
- run in foreground under the dedicated updater identity;
- use a bounded update cadence and resource limits controlled by AureaOS;
- do not configure arbitrary update hooks or shell commands;
- do not enable daemon self-management outside the AureaOS service lifecycle;
- preserve the active database when verification or update fails.

ClamD policy:
- local Unix socket only; no TCP listener;
- socket accessible only to the Aurea Shield broker identity/group;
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

The broker:
- authenticates the calling service/application using AureaOS identity and authorization;
- accepts typed scan requests with explicit file handles or approved paths and bounded budgets;
- validates file size/type and policy before submitting work;
- translates ClamAV results into stable AureaOS scan outcomes;
- records provenance, database version and scan limitations;
- prevents applications from choosing arbitrary ClamAV command-line options;
- controls quarantine and all remediation separately from the scanner process.

The broker must not trust a pathname supplied by an untrusted client without resolving it under the platform's file-access policy. Prefer already-open file descriptors or a broker-owned staging mechanism where the platform interface supports it. Do not expose the raw ClamAV socket to third-party apps.

## 7. Service lifecycle and ordering

The RPM currently ships no service units and creates no service accounts or writable database directories. That is intentional.

The future AureaOS-owned units must:
- use `User=` and `Group=` for the dedicated identities;
- set `NoNewPrivileges=yes`, a restrictive `UMask`, private temporary storage and filesystem protections;
- use systemd resource controls for CPU, memory, tasks and I/O where supported by the target Fedora 45 baseline;
- expose only the required database, trust, configuration, socket and runtime paths;
- start the scanner only after the database directory and trust anchor are available;
- start the updater independently, without granting it access to scanner IPC;
- coordinate reload/activation only after a successful verified update;
- stop cleanly and preserve the last known-good database on shutdown or failure.

Do not write service units until the account/group model, actual FreshClam file modes, SELinux labels and socket permissions have been verified.

## 8. Implementation gates

1. Confirm Fedora 45 `sysusers.d` and `tmpfiles.d` syntax and ownership semantics.
2. Build the two service identities and database group definitions.
3. Build root-owned minimal configuration files with identical database, certificate and FIPS-like settings.
4. Verify FreshClam creates/replaces files with scanner-readable group permissions under the intended UMask; adjust with a safe post-update ownership/permission strategy if necessary.
5. Verify ClamD local socket ownership and access from the broker identity only.
6. Add SELinux policy/labels and systemd sandboxing.
7. Add the updater and scanner units under AureaOS lifecycle control.
8. Add a narrow authenticated Rust broker adapter and connect it to the existing scan contracts.
9. Only then add the RPM to the KIWI image profile.

No service is enabled, no RPM has been installed on the host, and no production scanning/update path is claimed to exist.
