<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Architecture Documentation Index

This directory contains architecture decisions, implementation contracts, technical evaluations and product-facing architecture proposals. This index defines their authority and prevents similarly named documents from becoming competing sources of truth.

## How to read architecture documents

Use this authority order:

1. **Current implementation and its tests** establish what code exists. A document cannot override the source tree or prove that a build, test, CI run or hardware test passed.
2. **A current, explicitly approved decision or implementation contract** establishes the selected architecture and required behavior.
3. **A scoped technical evaluation or design proposal** informs a decision but does not approve an implementation or dependency unless it says so explicitly.
4. **Product direction and forward-looking foundations** describe intended capabilities, not shipped behavior.
5. **Historical snapshots and audits** preserve context only. Their implementation status must not be used as current status.

When sources disagree, do not silently merge them. Follow the newest decision within its stated scope, inspect the current implementation, and update the stale document with a link to the authoritative source. Keep a historical record when it explains why a decision changed.

## Platform, desktop and repository architecture

| Document | Authority and exclusive scope |
|---|---|
| [AureaOS Desktop Platform Architecture](AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md) | Primary current overview of the Fedora/AureaOS boundary, desktop layers, compositor, shell, APIs and platform ownership. |
| [AureaOS Native Framework Architecture](AUREAOS-NATIVE-FRAMEWORK-ARCHITECTURE.md) | Governing system-wide architecture for the AureaOS-owned framework: layers, runtime, service ownership, adapters, contracts, lifecycle, resources, security and migration away from Smithay. |
| [AureaOS Framework Ownership Map](AUREAOS-FRAMEWORK-OWNERSHIP-MAP.md) | Governing ownership inventory and long-term platform sovereignty map: system domains, replaceable distribution/provider boundaries, existing services, gaps, migration gates and audit limits. |
| [AureaOS Platform Foundations](AUREAOS-PLATFORM-FOUNDATIONS.md) | Forward-looking platform baseline and product-level system boundaries. It is not a second implementation inventory. |
| [Universal Desktop and Technology Strategy](UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md) | Product experience, accessibility, portability principles and technology-selection criteria; not the detailed platform implementation contract. |
| [Initial Architecture](INITIAL-ARCHITECTURE.md) | Historical early-development snapshot. Superseded for current structure and implementation status by the Desktop Platform Architecture and current source. Retain for provenance; do not use as a current status report. |
| [Platform Independence and Adapters](PLATFORM-INDEPENDENCE-AND-ADAPTERS.md) | Cross-cutting dependency-boundary decision, replaceable adapters and upstream compatibility policy. |
| [Technical Reference Boundaries](TECHNICAL-REFERENCE-BOUNDARIES.md) | Register of external projects and standards used as references; a reference is not an approved dependency. |
| [Linux Naming and Path Conventions](LINUX-NAMING-AND-PATH-CONVENTIONS.md) | Linux filesystem, service, identifier and interoperability naming policy. |
| [Project Maintenance and Audit](PROJECT-MAINTENANCE-AND-AUDIT.md) | Historical audit snapshot and maintenance evidence. Preserve as an audit record; current operating instructions live in the root [CONTRIBUTING](../../CONTRIBUTING.md), [Tools](../../tools/README.md) and scoped architecture documents. |

## Fedora, boot, storage, updates and hardware

| Document | Authority and exclusive scope |
|---|---|
| [Fedora Base](FEDORA-BASE.md) | Operational Fedora 45 base, image factory, build/recovery evidence and validation workflow. |
| [Fedora Technology and Dependency Policy](FEDORA-TECHNOLOGY-AND-DEPENDENCY-POLICY.md) | Governing package-source, native dependency, Rust toolchain, Cargo dependency and update policy. It complements Fedora Base; it does not duplicate the image workflow. |
| [GRUB2 and dracut Boot](GRUB2-AND-DRACUT-BOOT.md) | Selected UEFI Live ISO boot chain and its verification requirements. |
| [Btrfs Layout and Recovery](BTRFS-LAYOUT-AND-RECOVERY.md) | Selected installed-system filesystem and recovery ownership; not the Live ISO filesystem specification. |
| [Update Policy](UPDATE-POLICY.md) | Normative system update authority and release qualification rules. |
| [Hardware Requirements](HARDWARE-REQUIREMENTS.md) | Supported hardware classes, minimum requirements and certification expectations. |
| [Multi-Monitor Policy](MULTI-MONITOR-POLICY.md) | Product limit and policy for active display outputs. |
| [External Services Register](EXTERNAL-SERVICES.md) | Inventory of external services and integration status, including planned versus active use. |

## Compositor, rendering, display and input

| Document | Authority and exclusive scope |
|---|---|
| [Desktop Rendering and Media Pipeline](DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md) | Cross-component rendering snapshot: visible desktop composition, asset pipeline, media handoff and current implementation gates. |
| [Wayland Surface Lifecycle](WAYLAND-SURFACE-LIFECYCLE.md) | Narrow implementation note for native surface lifecycle and current SHM limitations. |
| [Input Event Coverage](INPUT-EVENT-COVERAGE.md) | Source/API coverage audit for Smithay input events; audit evidence is not proof of physical-device behavior. |
| [Touchpad Compatibility](TOUCHPAD-COMPATIBILITY.md) | Hardware/transport research and feature compatibility matrix for touchpads. |
| [Display Intelligence](DISPLAY-INTELLIGENCE.md) | Forward-looking display capability discovery and mode-selection subsystem design. |
| [Capture–Compositor Adapter](CAPTURE-COMPOSITOR-ADAPTER.md) | Narrow CPU-frame delivery and session-inbox boundary between compositor and capture core. |
| [Smithay GLES2/EGL Capture Target Design](SMITHAY-GLES-CAPTURE-DESIGN.md) | Detailed compositor-owned offscreen target, ordered scene rendering and synchronous screenshot readback implementation. |
| [Screen Capture and Recording](SCREEN-CAPTURE-AND-RECORDING.md) | End-to-end capture product/service architecture, authorization, portals, recording and audio pipeline. These three capture documents have distinct scopes and must not be treated as interchangeable. |
| [Desktop Items and Stacks](DESKTOP-ITEMS-AND-STACKS.md) | Desktop file/launcher item and visual-stack behavior. |
| [Desktop Trash Integration](DESKTOP-TRASH-INTEGRATION.md) | Trash artwork pipeline, runtime ownership and filesystem integration. |

## Shared APIs, services, identity and security

| Document | Authority and exclusive scope |
|---|---|
| [AureaOS Application API Architecture](AUREAOS-APPLICATION-API-ARCHITECTURE.md) | Shared application-facing contract, metadata, permissions and compatibility model. |
| [AureaOS Clipboard and History](AUREAOS-CLIPBOARD-AND-HISTORY.md) / [Italiano](AUREAOS-CLIPBOARD-AND-HISTORY.it.md) | Shared system clipboard, application API permissions, history policy and persistence boundary. Runtime persistence and IPC remain pending. |
| [Aurea Notification Service](AUREA-NOTIFICATION-SERVICE.md) / [Italiano](../it/ARCHITETTURA-SERVIZIO-NOTIFICHE.md) | System notification service core behind the shared `NotificationProvider` contract: identity, policy, history, expiry and presentation hand-off. Transport, Shell sink and durable history remain pending. |
| [AureaOS D-Bus Service Interfaces](AUREAOS-DBUS-SERVICE-INTERFACES.md) | Proposed session-bus names, methods, signals and error conventions; proposals are not evidence that services ship. |
| [Application System Services](APPLICATION-SYSTEM-SERVICES.md) | Cross-application service ownership and access principles. |
| [Aurea Appearance and Lumen](AUREA-APPEARANCE-AND-LUMEN.md) | System appearance preference contract and the separate planned environmental display adaptation service. |
| [Aurea Font Service Contract](AUREA-FONT-SERVICE-CONTRACT.md) | Shared font discovery, matching, fallback, resource and renderer integration contract. |
| [Aurea Text and Accessibility](AUREA-TEXT-AND-ACCESSIBILITY.md) | Shared text, emoji, voice and assistive-technology capability boundaries. |
| [Power Management Service](POWER-MANAGEMENT-SERVICE.md) | Power-management service API, authorization, policy and Fedora logind adapter status. |
| [System Time and Time Zones](SYSTEM-TIME-AND-TIMEZONES.md) | Exploratory separation of wall clock, monotonic clock and civil-time responsibilities. |
| [File Intelligence and Metadata](FILE-INTELLIGENCE-AND-METADATA.md) | Proposed file catalog, metadata, indexing and permission-aware query architecture. |
| [Aurea Wallet](AUREA-WALLET.md) | Credential and wallet product architecture, threat boundaries, Secure Vault and connectivity credential ownership. |
| [Connectivity and Security](AUREA-CONNECTIVITY-SECURITY-ARCHITECTURE.md) | Wi-Fi, Bluetooth, Proxy and VPN security policies, provider boundaries and Wallet integration. |
| [Aurea Intelligence](AUREA-INTELLIGENCE-AND-SYSTEM-AI.md) | System AI context, consent, privacy and action authorization boundaries; Roma's sole provider is ChatGPT. |
| [AureaOS Roma — Aurea AI, Provider Packages and Contact Bus](AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.md) / [Italiano](AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.it.md) | Approved Roma decision: AureaOS-owned capabilities, Aurea AI policy and permissions, detachable provider packages, and a transport-only contact bus. |
| [Aurea Intelligence Third-Party Developer API](AUREA-INTELLIGENCE-THIRD-PARTY-DEVELOPER-API.md) | Public app integration, AI client/action APIs, capability permissions and EU privacy requirements. |
| [Aurea AI Privileged Interface Security](AUREA-AI-PRIVILEGED-INTERFACE-SECURITY.md) | OS-attested host identity, provider isolation, private IPC, SELinux enforcement and fail-closed authorization. |
| [Quaero Unified Search and AI](QUAERO-UNIFIED-SEARCH-AND-AI.md) | Search/assistant interaction and query-routing product contract; Aurea Intelligence remains the AI orchestration owner. |

## Media and file formats

| Document | Authority and exclusive scope |
|---|---|
| [Aurea Media Service](AUREA-MEDIA-SERVICE.md) | Media service architecture, Fedora integration and capability tiers. |
| [Media Formats — English](MEDIA-FORMATS.md) and [Italian](MEDIA-FORMATS-it.md) | Paired language editions of the official product media-format registry. Keep policy content aligned; neither is a separate competing policy. |
| [AVIF/HEIC Decision — English](HEIF-AVIF-DECODER-DECISION.md) and [Italian](HEIF-AVIF-DECODER-DECISION-it.md) | Paired language editions of the decoder decision: AVIF selected for Fedora 45; HEIC/HEVC deferred. Keep both aligned. |

## Aurea Terminal

| Document | Authority and exclusive scope |
|---|---|
| [Terminal and Diagnostics](AUREA-TERMINAL-AND-DIAGNOSTICS.md) | Product-level terminal and diagnostic requirements, privacy expectations and acceptance criteria. |
| [Terminal Implementation](AUREA-TERMINAL-IMPLEMENTATION.md) | Detailed crate boundaries, process/session behavior, UX and implementation architecture. |
| [Terminal Text Backend Evaluation](AUREA-TERMINAL-TEXT-BACKEND-EVALUATION.md) | Focused evaluation of candidate terminal text backends; do not treat candidates as selected until the decision section and implementation agree. |
| [Terminal Text Rendering](AUREA-TERMINAL-TEXT-RENDERING.md) | Focused shaping/rasterization architecture and renderer-independent row/run boundary. |
| [Smithay Text Input Lifecycle Patch](SMITHAY-TEXT-INPUT-LIFECYCLE-PATCH.md) | Detailed Smithay 0.7 text-input lifecycle patch record and integration contract. The broader adapter policy remains in Platform Independence and Adapters. |

## Maintenance rules for this directory

1. Give each document one primary owner and one explicit scope. A document may link to another domain but must not redefine its contract.
2. Update the scoped authority first. Update summaries and overview documents by linking to it, not by copying its full specification.
3. When a decision changes, update the authoritative decision and mark the superseded document as historical or replace its conflicting current-status passage with a link.
4. Pair translated documents intentionally. Keep meaning, decision status, dates and version numbers aligned; do not merge language editions into one file.
5. Separate product intent, approved architecture, implementation status and verification evidence. Never turn a plan into an implementation claim.
6. Record the source commit and exact artifact for build, CI, test and hardware claims.
7. Do not delete historical audits or decision records merely because a newer design exists. Mark their authority boundary and preserve useful provenance.
8. Keep this index current whenever an architecture document is added, moved, renamed or retired.
