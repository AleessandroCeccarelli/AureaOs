<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Security and Lifecycle Audit — 2026-11-13

**Baseline revision:** `0ee00fbfa778cc75b0bd780dc2c847faa454c68a`  
**Scope:** current Rust workspace, compositor DRM/KMS and OpenGL ES lifecycle, Fedora KIWI bootstrap, rootfs permission audit.  
**Status:** partial source audit with initial remediation commits; not a security certification and not a declaration that AureaOS is production-hardened.

## Executive summary

The current baseline contains several good defensive measures: Rust ownership for device handles, libseat-mediated DRM opening, Wayland socket-name validation, live-client and bounded Wayland-object limits, explicit KMS surface cleanup, a restrictive bootstrap umask, package-name validation, rejection of pre-existing and repository-local rootfs targets, and package configuration inside systemd-nspawn.

The repository is still an early development system. The remaining gaps below must be addressed before describing the bootstrap or physical compositor path as hardened.

## Findings

### AUR-SEC-004 — Wayland surface resource exhaustion

**Severity:** Medium (local denial of service)

**Original exposure:** the server limited simultaneous Wayland clients to 64, but did not bound the number of `wl_surface` resources created by one client or by the compositor. A connected local client could create a large number of surfaces and consume compositor memory.





### AUR-SEC-001 — Rootfs permission audit is incomplete

**Severity:** High (hardening gap; no direct exploit demonstrated)

`tools/security/audit-rootfs-permissions.sh` checks selected ownership/modes for critical paths, scans world-writable filesystem objects across the rootfs (on the rootfs filesystem, excluding symlink metadata), checks SUID/SGID filesystem objects against an explicit allowlist and exact modes, and scans file capabilities with `getcap`. It does not yet enforce a comprehensive ownership/mode policy for all of `/var`, `/home`, `/run`, service state, or every installed path, and its symlink policy is incomplete.


### AUR-SEC-002 — systemd-nspawn capability policy is not a demonstrated minimum

**Severity:** High (hardening gap; no container escape demonstrated)


**Network remediation (2026-11-13):** `run_in_rootfs_private_network` now applies `--private-network` to KIWI NG's second stage and to the actual package installation/maintainer-script phase. dnf5 first updates indexes and downloads the complete package set in a network-enabled phase; installation then uses `--no-download` inside a private network namespace, so maintainer scripts cannot access the host network and missing archives fail closed. The host-side `KIWI NG --foreign` phase and dnf5 index/archive download phase still require network access; egress is not yet restricted at the network layer to Fedora mirrors only.

**Still unverified:** confirm support on the actual Fedora kernel/systemd/filesystem, verify the user-namespace mapping and rootfs ownership before/after nspawn, and run a disposable Fedora Linux 45 bootstrap. The capability set is still a selective drop list, not a demonstrated minimum allowlist. Validate that the Fedora package set configures successfully with networking disabled; any maintainer script that attempts network access will now fail by design.

### AUR-SEC-003 — Bootstrap target path has a privileged-operation race window

**Severity:** Medium (local race condition to investigate; exploitability depends on parent-directory control and timing)

The script checks that the destination does not exist and later performs privileged operations beneath that path. The destination's parent is normally user-writable. The source does not currently demonstrate an atomic reservation of the destination or protection against replacement of the target path between validation and subsequent privileged operations.

**Remediation in progress (2026-11-13):** the bootstrap no longer runs privileged KIWI NG, dnf5, maintainer-script, audit, or nspawn operations against the user-selected final pathname. It creates a root-owned private staging parent inside the pinned destination directory (mode `0711`, no write permission for the invoking user), then creates the rootfs itself as a root-owned `0700` directory beneath it. Building in the destination directory ensures the final rename stays within the same filesystem and Btrfs subvolume, avoiding cross-subvolume failures from a global `/var/tmp` staging location. `create_staging_parent.py` opens the destination parent with `O_NOFOLLOW`, checks the expected device/inode, creates the staging entry with `mkdirat`, opens it with `O_NOFOLLOW`, and sets mode `0711` through the pinned directory descriptor rather than a path-based `chmod`. The script enters that directory and verifies its inode before any build operation. Publication is delegated to `publish_rootfs.py`: it opens the staging parent and destination parent as directory file descriptors with `O_NOFOLLOW`, verifies root ownership/modes and the expected destination-parent device/inode, then calls `renameat2(RENAME_NOREPLACE)` through libc. It has no check-then-rename fallback; if the kernel/filesystem cannot provide atomic no-replace semantics, publication fails and staging is preserved. After the rename it changes the final rootfs top-directory mode from private `0700` to standard `0755` through the already-open staging inode descriptor, never by following the user-controlled destination pathname. The root-only Python fixtures cover staging-parent identity/mode, inode-preserving publication, final `0755` mode, and existing directory/symlink collisions. These fixtures are retained for manual local execution; GitHub Actions workflows are manual-only and are not run as part of this development cycle.

**Remaining limitations:** the root-only fixtures exercise staging creation and atomic publication primitives, not a full concurrent end-to-end bootstrap under adversarial scheduling. The final directory can be renamed by its owner after the post-publication identity check, and a completed Fedora rootfs build has not yet been run with the new staging flow. Keep this finding open until a disposable end-to-end bootstrap and targeted race testing confirm the behavior on the supported Fedora environment.

## AUR-SEC-005 — Unsound and unmaintained transitive math dependency

**Severity:** Informational dependency risk; no patched upstream release is available.

`Cargo.lock` resolves `cgmath 0.18.0` as a transitive dependency of `legacy compositor backend`. The historical `cargo audit` run reported both [RUSTSEC-2026-0196](https://rustsec.org/advisories/RUSTSEC-2026-0196.html) (unmaintained crate) and [RUSTSEC-2026-0197](https://rustsec.org/advisories/RUSTSEC-2026-0197.html) (safe `Matrix2/3/4::swap_columns` calls with identical indices can cause undefined behavior). RustSec lists no patched `cgmath` release. The `cargo audit` job completed successfully, but these informational advisories were emitted and must not be mistaken for a clean dependency report.



### AUR-DRM-001 — KMS clear failures are followed by dependent-resource release

**Severity:** High (display-resource lifecycle risk; hardware failure scenario not reproduced)

The original baseline cleared its surface and CRTC ownership maps even if one or more KMS clear operations failed, and then released GBM/OpenGL ES resources during session pause. That behavior could discard userspace ownership while the kernel might still be scanning out a framebuffer.


### AUR-DRM-002 — Graphics backend initialization is best-effort and can leave an output without a render path

**Severity:** Medium (availability/consistency issue; not a privilege escalation)

**Initial remediation (2026-11-13):** initial server construction now creates KMS surfaces only for devices with both GBM and OpenGL ES ready, and registers logical outputs only after KMS surface creation succeeds. If logical output registration itself fails, the created surface manager remains owned by server state for orderly cleanup rather than being dropped immediately. Udev device integration uses the same dependency gate; connector refresh initializes KMS surfaces before publishing the reconciled output set. If KMS recovery fails after pause or connector change, stale Wayland output globals are withdrawn. Existing surfaces are not replaced unless their KMS clear succeeds.

The baseline initialized GBM and OpenGL ES independently and could register logical outputs before confirming that the complete render path existed. Pending frames were later cancelled when a dependency was missing.

**Additional source correction (2026-11-13):** review of the deferred connector-change path found that it refreshed/published logical outputs before recreating KMS surfaces after session activation. The order is now reversed: native KMS surfaces are restored first, logical outputs are reconciled second, and stale globals are withdrawn if either step fails. This correction is awaiting Fedora runtime validation.


### AUR-VK-001 — Offscreen OpenGL ES validation is not physical KMS validation

**Severity:** Release gate (not a code vulnerability)


The source explicitly implements a clear-only scanout path; scene composition is not yet connected.


## Verified defensive measures

- Confirmed Udev DRM device removal uses `DrmSurfaceManager::release_after_device_removal()` and performs no KMS disable ioctl after the kernel has reported removal; notifier, GBM, OpenGL ES, and DRM owners are then released in dependency order. Generic KMS clear failures during pause/reconfiguration still need an explicit quarantine/retry owner.

- DRM device paths must be absolute and devices are opened through the active libseat session.
- The opened DRM device identity is checked against the Udev identity before integration.
- Wayland socket names are restricted to a basename with a bounded ASCII character set.
- The Wayland server limits simultaneous live clients.
- OpenGL ES device extension selection is based on advertised device support, and DRM-associated selection requires the DMA-BUF interop extension plan.
- KMS surfaces have explicit clear logic and a best-effort Drop fallback.
- Bootstrap uses `set -Eeuo pipefail`, `umask 077`, validates package manifest tokens, rejects an existing target and repository-local targets, builds inside a root-owned staging parent pinned by directory descriptors, and publishes with `renameat2(RENAME_NOREPLACE)`; runtime validation on Fedora is still pending.
- Package configuration is run through systemd-nspawn rather than directly on the host.
- Temporary `policy-rc.d` cleanup is registered on script exit.

These are source-level observations, not proof against all runtime or kernel-level failures.

## Verification record

- The dependency-audit job in that historical run completed successfully but emitted `cgmath 0.18.0` advisories `RUSTSEC-2026-0196` and `RUSTSEC-2026-0197`; see AUR-SEC-005. No fixed upstream version was available.
- OpenGL ES shader compilation and `spirv-val --target-env OpenGL ES1.3` were reported passing in an earlier Fedora validation.
- Initial KMS cleanup-retention and retry unit coverage is hardware-independent and does not exercise the legacy compositor backend/kernel KMS operation. Partial initialization now also returns and retains the partially populated manager.
- Rootfs capability scanning treats `getcap` execution errors as audit failures; world-writable and SUID/SGID traversals fail closed when `find` exits unsuccessfully.
- The rootfs permission fixture passed in the historical GitHub Actions run `43485619945`. The new staging-parent and atomic-publication Python fixtures are wired into the manual-only workflow but have not been run in this cycle.
- Source review includes the baseline and remediation commits recorded in this report; the current `main` source revision at this update is `380ce1a1dbd0e6af5fa0b2fd9878dc2350814c1d`.
- Source review includes the baseline and remediation commits recorded in this report; the current `main` revision at this update is `dbb73df853dac0711f7901b1058db71446dac638`.

## Release gates

1. Execute the rootfs staging-parent, atomic-publication, and permission-audit fixtures as root, then validate the allowlist against a disposable completed Fedora rootfs on Fedora.
2. Validate the protected staging and atomic `renameat2(RENAME_NOREPLACE)` publication flow with a disposable end-to-end Fedora KIWI bootstrap on Fedora, including id-mapped private-user behavior, then add concurrent race testing.
4. Complete KMS quarantine semantics for terminal destruction/device removal and add multi-output fault injection; hotplug rollback retention is only an intermediate mitigation.
5. Make render readiness and degraded-output behavior explicit across startup and Udev hotplug.
8. Resolve or explicitly accept the transitive `cgmath 0.18.0` advisories by reviewing a maintained legacy compositor backend replacement; do not silence RustSec findings without a code-level rationale.

**Conclusion:** AureaOS has a promising defensive foundation, but the bootstrap and physical graphics lifecycle still have material hardening work outstanding. No claim of complete security should be made at this stage.


## Follow-up verification — 2026-11-17


`cargo audit` also exited successfully, but reported the two already tracked allowed warnings for transitive `cgmath 0.18.0`: RUSTSEC-2026-0196 (unmaintained) and RUSTSEC-2026-0197 (unsound `swap_columns` behavior for identical indices). No patched upstream release is available. This result is **not** a clean dependency audit and does not close AUR-SEC-005; continue evaluating a maintained legacy compositor backend release or a reviewed revision that removes `cgmath`. No suppression or unreviewed lockfile override was introduced.


## 2026-11-17 — legacy compositor backend dependency investigation

- The locked crates.io release legacy compositor backend still brings in `cgmath 0.18.0`, which triggers the tracked RustSec advisories AUR-SEC-005.
- Upstream legacy compositor backend master has removed `cgmath` in favor of `glam` (upstream commit `812bd33259ff58810dadef6086d8385eeac1ca55`).
- The current upstream master head (`33323a917af13676875c27fb7748ffdaea5f4c2f`) is substantially ahead of the released 0.7.0 API. A trial pin caused compositor API incompatibilities (Wayland dispatch/delegate changes, input time, output properties and DMA-BUF plane API), so the trial pin was not retained.
- AureaOS remains on the released legacy compositor backend for build stability. Do not suppress the advisories or force a lockfile-only override. Re-evaluate when legacy compositor backend publishes a compatible release containing the upstream `cgmath` removal; alternatively assess a narrowly scoped maintained patch only if the risk warrants the maintenance cost.
- This is a dependency warning, not evidence that legacy compositor backend itself is unmaintained. Upstream repository activity was confirmed in November 2026.
