<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Compliance and Trust Framework

**Status:** adopted repository-wide engineering baseline. This framework establishes mandatory design and development requirements; it is not a legal opinion, conformity assessment, certification, or claim that AureaOS currently complies with every law listed here.

## Purpose

AureaOS must be designed, implemented, documented and released with security, privacy, accessibility, consumer/product obligations and software-supply-chain responsibilities considered from the beginning. These are system-wide constraints, not optional finishing work.

This framework applies to the complete repository: platform services, compositor, shell, applications, APIs, installers, image/build definitions, update infrastructure, documentation, telemetry, network integrations and release artifacts. A component inherits the requirements relevant to the data, capabilities, users and distribution model it handles.

## Normative hierarchy

1. Applicable legislation and binding regulatory decisions.
2. This repository-wide baseline and the focused policies linked below.
3. Approved architecture contracts and ADRs.
4. Component implementation and local documentation.

A lower-level design must not weaken a higher-level requirement. If a conflict or uncertainty is found, stop the affected design decision, record the issue and resolve it before implementation or release. Where legal applicability depends on distribution, commercial activity, organizational role, product classification or jurisdiction, record the assumptions rather than treating applicability as automatic.

## Mandatory policy set

| Document | Repository-wide responsibility |
|---|---|
| [Engineering and Compliance Baseline](ENGINEERING-AND-COMPLIANCE-BASELINE.md) | Common rules, ownership, change gates and evidence |
| [EU Regulatory Matrix](EU-REGULATORY-MATRIX.md) | Applicable-law screening, scope, dates and open questions |
| [Security Requirements](SECURITY-REQUIREMENTS.md) | Threat modelling, trust boundaries, secure lifecycle and vulnerability handling |
| [Privacy by Design](PRIVACY-BY-DESIGN.md) | Personal-data inventory, lawful purpose, minimization, user control and retention |
| [Accessibility Requirements](ACCESSIBILITY-REQUIREMENTS.md) | Accessible desktop, apps, controls, assistive technologies and verification |
| [Vulnerability and Update Policy](VULNERABILITY-AND-UPDATE-POLICY.md) | Coordinated disclosure, security updates, provenance and response readiness |
| [Product Conformity Roadmap](PRODUCT-CONFORMITY-ROADMAP.md) | Evidence, release gates, applicability decisions and accountable follow-up |

## Component responsibility

Every component owner must:
- identify the data it receives, creates, stores, transmits and deletes;
- identify privileged operations, callers, trust boundaries and failure modes;
- document security, privacy and accessibility requirements relevant to its domain;
- define explicit ownership, narrow interfaces, lifecycle and error behavior;
- preserve user control and avoid hidden collection or privileged fallback behavior;
- state implementation status honestly and link to evidence;
- notify dependent components when a contract or risk changes.

A central policy or UI does not replace enforcement by the service that owns the protected operation. A capability declaration is not authorization. A consent screen is not enforcement. A passing build is not proof of security, accessibility or legal conformity.

## How to apply this framework

Use the baseline when creating or changing any repository component. The focused documents define requirements; they do not authorize premature abstractions or monolithic cross-domain managers. Keep the existing modular architecture: small files, one responsibility per file, domain-owned managers and explicit contracts.

The project is under active development. Record gaps as open engineering work; do not describe a requirement as implemented merely because it is documented.
