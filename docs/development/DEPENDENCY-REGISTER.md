<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Dependency Register

## Purpose and current baseline

This file is the short index for the AureaOS external dependency register. The full repository-backed manifest and platform census, architectural decisions, replacement prerequisites and follow-up audits are maintained in:

- [AureaOS External Dependency Audit — 30 December 2026](../architecture/AUREAOS-DEPENDENCY-AUDIT-2026-12-30.md)

The audit inspected the root workspace manifest, all 42 package manifests, the committed root `Cargo.lock`, the Fedora technology policy and `tools/iso/fedora/config.xml`.

At the inspected revision, the root `Cargo.lock` is present and contains 378 package records representing 349 distinct package names. These counts include AureaOS workspace crates and transitive dependencies; they are not the number of direct third-party dependencies. The previous statement in this register that the root lockfile was absent was stale and is superseded by the audit.

## Governing ownership rule

AureaOS owns its service contracts, product behavior, policies, resource ownership, lifecycle, recovery and user experience. External libraries may provide maintained platform mechanisms, standards implementations, algorithms and format support behind narrow AureaOS-owned boundaries.

A dependency must not become the unreviewed owner of an AureaOS domain or force the architecture of Session, Display, Input, Compositor, Shell or another first-party service.

The objective is **architectural independence and replaceability**, not the unrealistic goal of reimplementing every Linux platform mechanism and every standards library.

## Current high-level decisions

| Area | Baseline decision |
|---|---|
| Session / libseat | Replace with one AureaOS-owned Session backend after the full logind/device lifecycle is implemented. |
| Event loop / calloop | Shared foundational dependency; review its boundary and ownership before considering replacement. |
| Input / libinput | Keep the maintained Linux input engine; AureaOS owns normalized input contracts, policy and lifecycle. |
| DRM / GBM / Mesa | Keep platform mechanisms; AureaOS owns KMS policy, scanout, resource lifetime and recovery. |
| Wayland | Keep protocol and client/server libraries; AureaOS owns compositor behavior and service lifecycle. |
| D-Bus / zbus | Keep transport; AureaOS owns service contracts, authorization and policy. |
| Cryptography | Keep established implementations; do not write home-grown cryptographic primitives. |
| Fonts, media and formats | Keep focused engines where appropriate; define coherent AureaOS pipelines and avoid duplicate stacks. |

These are initial architectural classifications, not claims that all call sites, native linkages, transitive licenses or runtime behavior have already been verified.

## Required review for new dependencies

Before adding an external dependency to a core domain, record:
1. the capability and exact use case;
2. the AureaOS service owner and adapter boundary;
3. why existing platform mechanisms or workspace services are insufficient;
4. license, maintenance, security and native dependency implications;
5. the replacement or upgrade condition;
6. the validation plan.

## Audit status

- Manifest census and initial direct-dependency classification: recorded in the full audit.
- Cargo lockfile presence and package counts: confirmed.
- Fedora image package manifest: inspected.
- Direct call-site and feature audit: pending.
- Native linkage and RPM closure: pending.
- Transitive license and security audit: pending.
- Build, test, CI, ISO and hardware validation: not performed as part of this documentation pass.

No dependency is removed or replaced merely by this inventory. Replacement work requires a complete capability contract, migration plan and validation criteria.
