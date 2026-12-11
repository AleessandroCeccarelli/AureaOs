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
- Hardened services: `aurea-shield-clamd.service`, `aurea-shield-freshclam.service`
- Update schedule: `aurea-shield-freshclam.timer`
- Talos CVD trust anchor: `/usr/share/aurea-shield/clamav/certs/`
- Intended database location: `/var/lib/aurea-shield/clamav/`

The RPM provisions dedicated non-login service identities, database/runtime directory ownership and hardened ClamD/FreshClam systemd units. The package does not enable these units. AureaOS still owns activation policy, SELinux policy, service health coordination and the authenticated Rust broker.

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
metadata, AureaOS-owned hardened systemd units and CVD trust material. Upstream
ClamAV systemd units are removed from the buildroot.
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

The approved service, identity, filesystem-permission, detached-signature and private-IPC boundaries are documented in [Aurea Shield — ClamAV Runtime Integration](../../docs/architecture/AUREA-SHIELD-CLAMAV-RUNTIME.md). The RPM now replaces upstream sample files with explicit root-managed configurations and provisions dedicated service identities and directory ownership. The packaged units are not enabled automatically. Do not enable them in a production image until FreshClam replacement-mode permissions, SELinux labels, sandbox compatibility and the broker's descriptor-based IPC boundary have been verified.

## Scope and next gate

This package provides the private engine, explicit configuration, dedicated
identities, protected directory layout and hardened service-unit definitions.
It does not yet constitute the complete Aurea Shield update pipeline or
production scanner integration. The next integration must verify actual
FreshClam atomic replacement permissions, SELinux policy, service sandbox
compatibility and the authenticated broker IPC boundary. The service must not expose
ClamAV commands to ordinary applications and must never silently accept
unsigned CVD data.

The RPM must be reviewed for its actual file list, RPATH, shared-library
closure, SELinux labeling and license notices before it is added to the KIWI
image profile.
