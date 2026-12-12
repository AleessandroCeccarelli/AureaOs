<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — Fedora ClamAV integration

AureaOS uses the ClamAV packages supplied by Fedora 45. It does not build,
install or replace a private ClamAV engine, libraries, executable paths or
parallel scanner/updater units.

## Package ownership

Install and update ClamAV through Fedora's package management:

- `clamav` / `clamav-lib`: engine libraries and utilities;
- `clamd`: daemon and Fedora's `clamd@.service` template;
- `clamav-freshclam`: Fedora's FreshClam updater and
  `clamav-freshclam.service`.

Aurea Shield must not alter DNF repositories, pin a private ClamAV build, or
replace Fedora-owned systemd units. The administrator/image policy decides
whether the Fedora FreshClam service is enabled. Shield does not start, stop,
or schedule FreshClam when its own protection preference changes.

## Runtime integration

- Scanner unit: `clamd@scan.service`.
- Scanner socket: `/run/clamd.scan/clamd.sock`.
- Signature database: `/var/lib/clamav`.
- Scanner identity: `clamscan`.
- Socket access group: `virusgroup`.
- Transport: bounded ClamD `INSTREAM`; no FILDES/SCM_RIGHTS requirement and
  no pathname fallback.
- Maximum stream size: 100 MiB, matched by the Aurea Shield client and the
  `StreamMaxLength` setting.

The adjacent `clamd.conf` is a reference profile for AureaOS image
provisioning. It is not installed over Fedora configuration by this
repository workflow. Provisioning must preserve an existing administrator
configuration, validate the effective ClamD configuration, and ensure the
Shield service has the required socket-group access before enabling scanning.

## Trust and update policy

Fedora's FreshClam owns database retrieval and replacement using the Fedora
package configuration. Aurea Shield consumes the resulting local database and
reports scanner/database health. The previous private Talos certificate
directory, custom database directory, custom FreshClam timer and isolated
ClamAV 1.5.5 runtime are retired from the current Fedora integration path.
Detached-signature verification beyond the guarantees of the installed Fedora
ClamAV version remains a separately reviewed security requirement; do not
claim the 1.5.5 detached-signature workflow is active on Fedora's 1.4.7 build.

## Explicit non-goals

- No custom ClamAV RPM build.
- No second ClamD or FreshClam service namespace.
- No direct ClamAV socket access for ordinary applications.
- No changes to Fedora DNF repository configuration.
