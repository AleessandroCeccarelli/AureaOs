<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — Fedora ClamAV integration

AureaOS uses Fedora 45's packaged ClamAV 1.4.7. It does not build, install
or replace a private ClamAV engine, libraries, executable paths, scanner
units or updater units.

## Package ownership

Install and update ClamAV through Fedora's package management:

- `clamav` / `clamav-lib`: engine libraries and utilities;
- `clamd`: daemon and Fedora's `clamd@.service` template;
- `clamav-freshclam`: Fedora's FreshClam updater and
  `clamav-freshclam.service`.

Aurea Shield must not alter DNF repositories, pin a private ClamAV build,
replace Fedora-owned systemd units or overwrite administrator configuration.
The administrator/image policy decides whether Fedora's FreshClam service is
enabled. Shield never starts, stops or schedules FreshClam when its own
protection preference changes.

## Runtime contract

- Engine: Fedora ClamAV 1.4.7.
- Scanner unit: `clamd@scan.service`.
- Scanner configuration: `/etc/clamd.d/scan.conf`.
- Scanner socket: `/run/clamd.scan/clamd.sock`.
- Signature database: `/var/lib/clamav`.
- Scanner account: `clamscan`.
- Socket group: `virusgroup`.
- Socket mode: `0660`.
- Transport: bounded ClamD `INSTREAM`; no ClamD FILDES or pathname fallback.
- Maximum stream: 100 MiB; keep `StreamMaxLength 100M` aligned with the
  client hard ceiling.

The adjacent `clamd.conf` is a reference profile for image provisioning.
It is not automatically copied over `/etc/clamd.d/scan.conf`. Provisioning
must preserve administrator settings, validate the effective configuration
and verify the socket's owner/group/mode before enabling scanner use.

The repository provides an additive provisioning helper:

```bash
python3 tools/security/configure-fedora-clamd.sh --check
sudo python3 tools/security/configure-fedora-clamd.sh --apply
python3 tools/security/configure-fedora-clamd.sh --check
```

Review the check output before applying. The helper requires the Fedora ClamD
package, scanner account, socket group and database directory. It refuses
conflicting or duplicate active directives, active TCP listeners, symlink or
non-regular configuration files, and a configuration changed during the
operation. It backs up the original file, preserves its owner/mode and
unrelated directives, and atomically adds only missing required settings.
It does not start, stop, enable or reload ClamD or FreshClam. A missing
directive is reported by `--check` with exit status 2; conflicts and
precondition failures return a non-zero error.

The future Aurea Shield broker systemd service must include
`SupplementaryGroups=virusgroup`. Do not add ordinary desktop users or
applications to this group and do not make the ClamD socket world-accessible.
The broker service unit and its final composition root are not yet present.

## Descriptor boundaries

- Application to Shield broker: private IPC uses `SCM_RIGHTS` to register an
  already-open descriptor. The broker authenticates the peer and applies
  application capability/consent policy.
- Shield broker to ClamD: file bytes are sent through ClamD `INSTREAM` in
  bounded chunks. No descriptor is passed to ClamD.

SCM_RIGHTS remains part of the broker IPC design; it is not a ClamD transport
requirement.

## Trust and update policy

Fedora's FreshClam owns database retrieval and replacement using Fedora's
configuration. Aurea Shield consumes the resulting local database and reports
scanner/database health. The former private Talos certificate directory,
custom database directory, custom FreshClam timer and isolated ClamAV 1.5.5
runtime are retired from the current Fedora integration path.

Detached-signature verification beyond the guarantees of the installed
Fedora ClamAV version remains a separately reviewed security requirement.
Do not claim that the earlier 1.5.5 detached-signature experiment is active
on Fedora's 1.4.7 build.

## Explicit non-goals

- No custom ClamAV RPM build.
- No second ClamD or FreshClam service namespace.
- No direct ClamAV socket access for ordinary applications.
- No changes to Fedora DNF repository configuration.
- No automatic overwrite of administrator ClamD/FreshClam configuration.
