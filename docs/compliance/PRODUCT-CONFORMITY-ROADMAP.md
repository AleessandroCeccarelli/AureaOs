<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Product Conformity Roadmap

**Status:** adopted roadmap. This is a sequence of evidence and implementation work, not a certification declaration.

## 1. Objective

Build the engineering, operational and documentary evidence needed to determine which EU product, cybersecurity, privacy and accessibility obligations apply to AureaOS and to demonstrate compliance where required. Keep product classification and legal role decisions explicit.

## 2. Work sequence

### Phase 1 — Product and operator classification

- Identify the legal entity or person placing each AureaOS build on the EU market or supplying it to users.
- Record commercial/non-commercial activity, distribution channel, consideration/payment, bundling and support model.
- Determine product classification and roles under CRA, Product Liability Directive, EAA and any relevant national implementation.
- Screen NIS2 and other entity/service-specific regimes based on sector, size and services.
- Record assumptions, evidence, legal questions and review owner.

**Exit evidence:** dated applicability decision for the actual release/distribution model, with unresolved issues clearly listed.

### Phase 2 — Repository and product inventory

- Map crates, processes, services, applications, APIs, data stores, network endpoints, hardware access and external providers.
- Identify component owner, privilege level, supported lifecycle and users.
- Inventory direct/transitive dependencies, licenses, provenance and generated artifacts.
- Identify personal-data processing and sensitive capabilities.
- Map accessible user workflows and critical system surfaces.

**Exit evidence:** maintained component/data/dependency inventory with traceability to source and release.

### Phase 3 — Secure and privacy-respecting architecture

- Threat model privileged and externally reachable domains.
- Verify peer identity, authorization, ownership and revocation boundaries.
- Define secure defaults, bounded resources, failure handling and update trust.
- Complete data inventories, purpose/legal-basis analysis where applicable, retention and deletion.
- Define processor/provider disclosures and external transfer controls.
- Document high-risk processing and DPIA decisions where applicable.

**Exit evidence:** reviewed domain threat models and privacy records; high-risk unresolved issues have owners and mitigations.

### Phase 4 — Accessible platform and applications

- Implement semantic UI contracts, keyboard operation and visible focus.
- Preserve accessibility across toolkit, Shell, compositor and applications.
- Implement scaling, contrast, motion preferences and non-visual status.
- Integrate assistive technologies through established interoperability mechanisms.
- Evaluate installation, recovery, update and support experiences.

**Exit evidence:** documented assistive-technology and keyboard evaluation of critical workflows, limitations and remediation plan.

### Phase 5 — Vulnerability and update operations

- Establish private reporting monitoring, triage ownership and coordinated disclosure.
- Determine CRA reporting role and implement applicable reporting workflow.
- Establish signed update metadata, artifact provenance, rollback/downgrade policy and supported security update process.
- Retain release, dependency and vulnerability evidence.
- Define support period and end-of-support communication.

**Exit evidence:** operationally exercised response and update procedures with recorded results. Do not call them production-ready before exercise.

### Phase 6 — Release conformity assessment

- Freeze the exact product scope, version and supported hardware/software configuration.
- Complete the applicable legal requirements mapping and risk assessment.
- Assemble technical documentation, component inventory/SBOM, security evidence, accessibility evidence, user information and release traceability as required.
- Resolve or explicitly disposition all release-blocking gaps.
- Obtain qualified legal/conformity review where required.
- Make only claims supported by evidence and the applicable legal route.

**Exit evidence:** signed internal release decision and complete evidence set for the exact release artifact. This is not a substitute for any formal assessment, declaration, marking or notified-body process required by law.

## 3. Release-blocking principles

A release or market-conformity claim must not proceed while any of the following remain unresolved:
- product/operator classification is unknown where it affects legal duties;
- a critical security boundary or privileged operation lacks enforceable authorization;
- a known exploitable critical vulnerability has no adequate mitigation;
- update artifact authenticity and integrity are not established;
- sensitive personal-data processing lacks a defensible purpose, transparency or control;
- essential workflows are inaccessible in ways that breach applicable requirements;
- technical documentation or user information required by applicable law is missing;
- a material claim cannot be tied to the exact shipped artifact and evidence.

The release owner must record any legally permissible exception and its basis; engineering teams must not waive statutory obligations by project decision.

## 4. Continuous maintenance

Reassess after material changes to product scope, distribution, operator, commercial model, target users, services, data processing, dependencies, security incidents, EU legislation or national implementation. Keep the regulatory matrix dated and version-controlled.

## 5. Current project status

This roadmap is adopted. The repository has not thereby completed a legal applicability assessment, CRA conformity process, GDPR accountability exercise, EAA accessibility assessment or product-safety review. Treat each phase as open until evidence is recorded.
