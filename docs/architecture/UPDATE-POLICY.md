<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Update Policy

> **OFFICIAL SYSTEM UPDATES: AUREA UPDATE ONLY**
>
> AureaOS does not support direct Fedora/DNF system updates on an installed AureaOS system. Running `sudo dnf update`, `sudo dnf upgrade`, `dnf distro-sync`, `dnf system-upgrade`, PackageKit update operations, or another package-management path that changes the operating-system base bypasses AureaOS qualification and is unsupported. Such operations can make the desktop, graphics stack, boot process, services, or other system components incompatible. AureaOS cannot guarantee the stability or recoverability of a system modified this way.

## 1. Decision and scope

AureaOS is an independently maintained Fedora-derived distribution. Fedora Linux 45 is the selected upstream foundation for Roma 1.0; it supplies upstream software and platform infrastructure. AureaOS is a small independent project and does not have the engineering, release, testing, security-response, or mirror infrastructure of Fedora/Red Hat.

For this reason, AureaOS adopts a deliberately controlled update policy:

**Aurea Update is the only official and supported mechanism for updating an installed AureaOS system.**

No direct upstream Fedora update is considered approved for an AureaOS installation merely because Fedora has published it, it is signed, or it is available from a Fedora mirror. Upstream authenticity does not establish integration compatibility with the exact AureaOS release.

This policy applies to the complete operating-system base and first-party AureaOS components, including kernel, firmware, graphics drivers and userspace, Mesa, system libraries, systemd, input, audio, boot components, desktop, compositor, shell, services, and applications that are part of the system image.

## 2. Responsibilities

- **Fedora upstream** remains the upstream source of selected packages, fixes, and platform infrastructure.
- **AureaOS maintainers** decide which upstream package versions and first-party components are qualified for each AureaOS release.
- **Aurea Update** is the sole supported client and transaction coordinator for official system updates.
- **AureaOS repositories**, when operational, publish only the package sets and metadata approved for the corresponding AureaOS release.

AureaOS does not promise to mirror all Fedora packages, maintain a Fedora fork, or reproduce enterprise-scale infrastructure. The project will keep the supported package set intentionally curated and limited to the resources it can responsibly maintain.

## 3. What users must and must not do

- Use **Aurea Update** for official system updates.
- Do not use DNF5 directly to update, synchronize, upgrade, downgrade, or replace the installed operating-system package set.
- Do not enable Fedora updates, COPR, RPM Fusion, third-party RPM repositories, or other package sources for system-level updates unless a future AureaOS release explicitly documents and supports that source.
- Do not use PackageKit, unattended-upgrades, third-party update agents, or scripts to bypass Aurea Update.
- Do not assume that a manually installed Fedora package is compatible with AureaOS.

The terminal remains available for development, diagnostics, and supported administrative tasks. This does not make direct DNF system updates a supported maintenance path. Administrative privileges can bypass policy controls; AureaOS cannot technically guarantee the behavior of a machine after an administrator deliberately modifies the package base outside Aurea Update.

## 4. Build-time repositories are not runtime update channels

The Fedora repositories referenced by the KIWI image definition are build inputs used to assemble the image and resolve the selected Fedora package set. Their presence in the build configuration does not authorize installed AureaOS systems to consume live Fedora updates directly.

The installed system must be configured so that Fedora repositories are not an enabled direct system-update channel. The future AureaOS update infrastructure must provide the approved package sources and release metadata used by Aurea Update.

This is a product and release requirement. The current KIWI profile still contains Fedora repository definitions for image construction; runtime repository isolation and enforcement are **not yet implemented merely by this document**.

## 5. Qualification before publication

An update may enter the official AureaOS stable channel only after the maintainers have reviewed its provenance and package metadata and qualified the resulting system composition for the target AureaOS release.

Qualification should cover, as applicable:

- package signatures, checksums, repository metadata, and release provenance;
- exact package versions, dependency closure, conflicts, obsoletes, and unexpected removals;
- compatibility with the supported Fedora base and AureaOS component versions;
- boot, kernel, firmware, graphics, DRM/KMS, Mesa/EGL/GLES, input, audio, networking, system services, and desktop-session integration;
- security impact and urgency;
- a documented release manifest and a way to withdraw a defective publication.

A successful package-manager transaction or upstream package signature alone is not sufficient qualification.

## 6. Release channels and limitations

AureaOS may introduce internal, preview, and stable channels when the project has the capacity to operate them. A package must not be described as qualified until the relevant checks have actually run and their results have been recorded.

The project is small and cannot promise enterprise-grade availability, 24/7 response, universal hardware certification, or zero regressions. The official update path is designed to reduce compatibility risk; it is not an absolute guarantee that failures can never occur.

Security fixes must be prioritized and qualified as quickly as the project can responsibly manage. This policy must not be interpreted as permission to leave known vulnerabilities unaddressed indefinitely.

## 7. Implementation status and release gate

The policy is adopted now. Enforcement is a separate engineering deliverable and must be completed before AureaOS is presented as a supported installed distribution.

Release gates include:

1. Disable or remove enabled direct Fedora runtime update repositories in the installed system while retaining the Fedora repositories needed by the KIWI build environment.
2. Disable unattended and graphical package update paths that can mutate the system outside Aurea Update.
3. Prevent ordinary DNF update/upgrade operations from silently changing the installed base; provide a clear AureaOS message directing users to Aurea Update.
4. Ensure Aurea Update has an authenticated, signed, versioned package source and validates the complete transaction before applying it.
5. Keep administrative recovery and diagnostics possible without turning them into an alternate supported update channel.
6. Verify the policy in the built image and on a real installed system, including attempts through DNF5, PackageKit, system-upgrade tools, and background services.
7. Document the warning in the installed system, terminal help, user documentation, release notes, and first-run/update UI.

Do not claim that direct DNF updates are already disabled until the enforcement implementation and its tests are present in the image.

## 8. Relationship with Aurea Time

Aurea Time owns the AureaOS backup and restore experience for user data and the system scope explicitly supported by Aurea Time. This update policy does not redefine Btrfs as a backup system and does not assign update rollback responsibilities to Btrfs. Update transaction recovery and Aurea Time backup/restore are separate responsibilities and must be designed and documented independently.

## 9. Normative rule

For an installed AureaOS system, the official supported system-update path is **Aurea Update and no other package manager or external update service**. Direct Fedora/DNF system updates are unsupported and may break AureaOS. This warning must be visible wherever users are instructed how to maintain or update the operating system.
