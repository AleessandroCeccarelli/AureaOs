<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — ClamAV runtime package

This directory defines the isolated ClamAV 1.5.5 engine package. The package
is named `aurea-shield-clamav`; it deliberately does not own Fedora's
`/usr/bin/clamscan`, `/usr/bin/freshclam`, `/usr/sbin/clamd`, or Fedora's
ClamAV library paths.

## Runtime layout

- Engine and utilities: `/usr/libexec/aureaos/clamav/1.5.5/`
- Managed configuration: `/etc/aurea-shield/clamav/clamd.conf` and `freshclam.conf`
- Service identities: `/usr/lib/sysusers.d/aurea-shield.conf`
- Filesystem layout: `/usr/lib/tmpfiles.d/aurea-shield.conf`
- Talos CVD trust anchor: `/usr/share/aurea-shield/clamav/certs/`
- Intended database location: `/var/lib/aurea-shield/clamav/`

The RPM provisions dedicated non-login service identities and the database/runtime directory ownership model. It still does not install or enable systemd service units; lifecycle, sandboxing, SELinux policy and the authenticated Rust broker remain AureaOS integration responsibilities.

## Source authentication and build dependencies

`tools/security/build-clamav-rpm.sh` downloads the official ClamAV 1.5.5
source archive, its detached GPG signature, the Talos public key, and the
json-c 0.18 source archive. Before building, it verifies:

1. ClamAV source SHA-256 against the reviewed release digest.
2. Talos primary-key fingerprint against the pinned fingerprint.
3. ClamAV detached source signature against that imported key.
4. json-c source SHA-256 against the pinned upstream release digest.

Fedora 45's `json-c-devel` package does not provide the static archive
required by ClamAV's recommended `ENABLE_JSON_SHARED=OFF` configuration.
To preserve symbol isolation, the RPM builds json-c 0.18 as a private
position-independent static library and links it into libclamav. The static
dependency is a build-time input and is not installed as a second runtime
library. Its MIT license is retained in the RPM license directory.

The GPG web-of-trust status is not used as a substitute for the explicit
Talos fingerprint pin. The build script fails closed on a mismatch.

## Runtime package boundary

The RPM intentionally contains only the private runtime executables,
shared libraries, managed ClamD/FreshClam configurations, sysusers/tmpfiles
metadata and CVD trust material. Upstream
systemd units are removed from the buildroot: Aurea Shield will define its
own service identity, sandboxing, update policy and activation lifecycle.
Development headers, static archives, manuals and HTML documentation are
also excluded from this runtime package.

## Build

On a Fedora 45 x86_64 build host with the required RPM, CMake, Rust and native
development toolchain installed:

```bash
bash tools/security/build-clamav-rpm.sh
```

The default workspace is `~/aurea-shield-rpm-build`. Override it with
`WORK_ROOT=/absolute/path` if desired. The script does not install the RPM
on the host.

## Runtime integration design

The approved service, identity, filesystem-permission, detached-signature and private-IPC boundaries are documented in [Aurea Shield — ClamAV Runtime Integration](../../docs/architecture/AUREA-SHIELD-CLAMAV-RUNTIME.md). The RPM now replaces upstream sample files with explicit root-managed configurations and provisions dedicated service identities and directory ownership. Do not start `clamd` or `freshclam` until AureaOS-owned service units, FreshClam replacement-mode verification, SELinux policy, systemd sandboxing and the broker boundary are implemented and reviewed.

## Scope and next gate

This package provides the private engine and upstream command-line utilities.
It does not yet constitute the Aurea Shield update pipeline or production
scanner service. Before enabling either, the next integration must add a
dedicated service identity, root-owned configuration and trust anchor,
protected database ownership, a FreshClam updater with detached-signature
enforcement, and a narrow local IPC/API boundary. The service must not expose
ClamAV commands to ordinary applications and must never silently accept
unsigned CVD data.

The RPM must be reviewed for its actual file list, RPATH, shared-library
closure, SELinux labeling and license notices before it is added to the KIWI
image profile.
