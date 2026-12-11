<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — ClamAV runtime package

This directory defines the isolated ClamAV 1.5.5 engine package. The package
is named `aurea-shield-clamav`; it deliberately does not own Fedora's
`/usr/bin/clamscan`, `/usr/bin/freshclam`, `/usr/sbin/clamd`, or Fedora's
ClamAV library paths.

## Runtime layout

- Engine and utilities: `/usr/libexec/aureaos/clamav/1.5.5/`
- Configuration samples: `/etc/aurea-shield/clamav/`
- Talos CVD trust anchor: `/usr/share/aurea-shield/clamav/certs/`
- Intended database location: `/var/lib/aurea-shield/clamav/`

The RPM does not create an updater service, scanner daemon, service account,
or writable database directory yet. Those belong to the next integration
step, after the runtime package has been built and inspected.

## Source authentication and build dependencies

`tools/security/build-clamav-rpm.sh` downloads the official ClamAV 1.5.5
source archive, its detached GPG signature, the Talos public key, and the
json-c 0.18 source archive. Before building, it verifies:

1. ClamAV source SHA-256 against the reviewed release digest.
2. Talos primary-key fingerprint against the pinned fingerprint.
3. ClamAV detached source signature against that imported key.
4. json-c source SHA-256 against the upstream published checksum.

Fedora 45's `json-c-devel` package provides the shared library but not the
static archive required by ClamAV's recommended `ENABLE_JSON_SHARED=OFF`
configuration. To preserve symbol isolation, the RPM builds json-c 0.18 as a
private position-independent static library and links it into libclamav.
The static dependency is a build-time input; it is not installed as a second
runtime library.

The GPG web-of-trust status is not used as a substitute for the explicit
Talos fingerprint pin. The build script fails closed on a mismatch.

## Build

On a Fedora 45 x86_64 build host with the required RPM, CMake, Rust and native
development toolchain installed:

```bash
bash tools/security/build-clamav-rpm.sh
```

The default workspace is `~/aurea-shield-rpm-build`. Override it with
`WORK_ROOT=/absolute/path` if desired. The script does not install the RPM
on the host.

## Scope and next gate

This package provides the private engine and upstream utilities. It does not
yet constitute the Aurea Shield update pipeline or production scanner service.
Before enabling either, the next integration must add a dedicated service
identity, root-owned configuration and trust anchor, protected database
ownership, a FreshClam updater with detached-signature enforcement, and a
narrow local IPC/API boundary. The service must not expose ClamAV commands to
ordinary applications and must never silently accept unsigned CVD data.

The RPM must be reviewed for its actual file list, RPATH, shared-library
closure, SELinux labeling and license notices before it is added to the KIWI
image profile.
