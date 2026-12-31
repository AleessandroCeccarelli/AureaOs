<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Architecture Documentation Index

This directory contains architecture decisions, implementation contracts, technical evaluations and product-facing architecture proposals. The current repository source and the root [Roadmap](../../ROADMAP.md) determine implementation status.

## Repository-wide compliance and trust framework

The [AureaOS Compliance and Trust Framework](../compliance/README.md) defines mandatory cross-repository security, privacy, accessibility and regulatory-screening requirements. Start with its [Engineering and Compliance Baseline](../compliance/ENGINEERING-AND-COMPLIANCE-BASELINE.md) before designing or changing a component. These policies supplement domain architecture contracts; they do not replace domain ownership or authorize monolithic implementations.

## How to read architecture documents

1. **Current source** establishes what code exists. It does not prove a build or runtime behavior.
2. **Approved current decisions and contracts** establish intended ownership and behavior.
3. **Technical evaluations and proposals** inform decisions but do not approve implementation or dependencies.
4. **Historical records** preserve context only and must not be used as current status reports.

When sources disagree, inspect the current source and follow the newest approved decision in its scope. Update stale documents rather than silently combining incompatible designs.

## Platform, desktop and repository architecture

| [Repository Inventory — 25 December 2026](AUREAOS-REPOSITORY-INVENTORY-2026-12-25.md) | Historical source-backed inventory of the 25 December tree. |
| [Repository Inventory Addendum — 30 December 2026](AUREAOS-REPOSITORY-INVENTORY-2026-12-30-ADDENDUM.md) | Corrections to compositor-relevant source status after the Fedora fast-forward. |
| [Compositor Foundation and Module Map](AUREA-COMPOSITOR-FOUNDATION.md) | Current scene foundation, modular ownership, implementation sequence and desktop-continuity goals. |

| Document | Scope |
|---|---|
| [AureaOS Desktop Platform Architecture](AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md) | Fedora/AureaOS boundary, desktop layers and platform ownership. |
| [AURORA](AURORA.md) | Operating model, service ownership, public APIs, adapters, lifecycle and roadmap. |
| [AURORA Service Catalog](AURORA/02-SERVICE-CATALOG.md) | Service domains and API ownership. |
| [AURORA Core Services and Interoperability](AURORA/08-CORE-SERVICES-AND-INTEROPERABILITY.md) | Shared IPC, event, identity, authorization and interoperability boundaries. |
| [AURORA Shared API Inventory](AURORA/09-SHARED-API-INVENTORY.md) | Source-backed inventory of current shared API domains, consumers, ownership candidates and migration risks. |
| [Platform Independence and Adapters](PLATFORM-INDEPENDENCE-AND-ADAPTERS.md) | Domain ownership and platform dependency boundaries. |
| [Technical Reference Boundaries](TECHNICAL-REFERENCE-BOUNDARIES.md) | External standards and projects used as technical references. |
| [Initial Architecture](INITIAL-ARCHITECTURE.md) | Historical early-development snapshot; not a current inventory. |

## Fedora, boot, storage, updates and hardware

| Document | Scope |
|---|---|
| [Fedora Base](FEDORA-BASE.md) | Fedora platform and image factory. |
| [Fedora Technology and Dependency Policy](FEDORA-TECHNOLOGY-AND-DEPENDENCY-POLICY.md) | Package sources and native dependency policy. |
| [GRUB2 and dracut Boot](GRUB2-AND-DRACUT-BOOT.md) | UEFI Live ISO boot chain. |
| [Btrfs Layout and Recovery](BTRFS-LAYOUT-AND-RECOVERY.md) | Installed-system filesystem and recovery. |
| [Update Policy](UPDATE-POLICY.md) | System update and release qualification rules. |
| [Hardware Requirements](HARDWARE-REQUIREMENTS.md) | Hardware requirements and certification expectations. |
| [Multi-Monitor Policy](MULTI-MONITOR-POLICY.md) | Active display output policy. |
| [External Services](EXTERNAL-SERVICES.md) | External service inventory and integration status. |

## Wayland, input, display and rendering

| Document | Scope |
|---|---|
| [Wayland Surface Lifecycle](WAYLAND-SURFACE-LIFECYCLE.md) | Surface lifecycle and SHM limitations. |
| [Wayland Frame Callback and Buffer Release Contract](AUREA-WAYLAND-FRAME-CALLBACK-AND-BUFFER-RELEASE.md) | One-shot frame callback delivery, generation-scoped completion and safe buffer-use release ownership. |
| [Aurea Input Architecture](AUREA-INPUT-ARCHITECTURE.md) | Input ownership, event flow and device policy. |
| [AURORA Input Service Boundaries](AURORA/10-INPUT-SERVICE-BOUNDARIES.md) | Current source-backed split between neutral Input core, Linux backend, keyboard contracts and Shell integration gaps. |
| [AURORA Device Lighting Service](AURORA/12-DEVICE-LIGHTING-SERVICE.md) | Peripheral lighting ownership, public Rust contract, provider rules and implementation status. |
| [AURORA Device Lighting Linux Provider Boundary](AURORA/13-DEVICE-LIGHTING-LINUX-PROVIDER-BOUNDARY.md) | Linux provider ownership, LED/backlight/HIDRAW boundaries, permissions, hotplug and lifecycle decisions. |
| [AURORA Device Lighting Endpoint Lifecycle](AURORA/14-DEVICE-LIGHTING-ENDPOINT-LIFECYCLE.md) | Endpoint identity, generations, state transitions, commands, events, session pause/resume and shutdown semantics. |
| [AURORA Device Lighting Runtime Composition](AURORA/15-DEVICE-LIGHTING-RUNTIME-COMPOSITION.md) | Current runtime lifecycle capabilities, provider ownership, service dependencies and unresolved session pause/resume coordination. |
| [Desktop Composition — Device Lighting Integration Blocker](AURORA/16-DESKTOP-COMPOSITION-DEVICE-LIGHTING-BLOCKER.md) | Source-backed gaps: production desktop does not yet compose AuroraRuntime or create the authoritative AureaSession instance. |
| [Desktop Composition — Session Ownership](AURORA/17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md) | Composition root ownership, libseat thread constraints, disable acknowledgement ordering and startup/shutdown sequencing. |
| [Session Disable — Quiescence and Acknowledgement](AURORA/18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md) | Bounded participant quiescence, RefCell borrow ordering, libseat Disable acknowledgement and fail-safe requirements. |
| [Session Pause — Participant Inventory](AURORA/19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md) | Source-backed distinction between current composition, required DRM/Input participants and conditional Device Lighting participation. |\n| [Session Coordinator — Dispatch and Failure Policy](AURORA/20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md) | Owner-thread dispatch, bounded synchronous participant quiescence, fail-closed Disable behavior, Enable recovery and startup/shutdown ordering. |
| [Desktop Composition — Current Ownership Map](AURORA/21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md) | Source-backed map of desktop entry, Shell, compositor worker, AURORA Runtime and Aurea Session boundaries; records integration gaps and lifecycle document split. |
| [Desktop Composition — Startup Sequence](AURORA/22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md) | Separates current Shell startup/readiness handshakes from future AURORA composition readiness requirements. |
| [Desktop Composition — Startup Failure and Rollback](AURORA/23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md) | Source-backed inventory of current Shell and AURORA Runtime rollback, plus ownership-based requirements for future composition. |
| [Desktop Composition — Normal Shutdown](AURORA/24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md) | Separates current Shell shutdown from future composition shutdown, session release and failure handling. |
| [Session Coordinator — Desktop Integration Boundary](AURORA/25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md) | Defines the future owner-thread/event-loop integration boundary, participant registration, Shell and Runtime separation, and current source blockers. |
| [Aurea Session — Domain Device Access and Resource Ownership](AURORA/26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md) | Defines the libseat registration versus consumer descriptor ownership, domain-specific access, close ordering, and current Input/Display/Lighting boundaries. |
| [Session Device Release, Revocation and Partial-Failure Contract](AURORA/27-SESSION-DEVICE-RELEASE-REVOCATION-FAILURE.md) | Defines verified release, close failures, partial cleanup, descriptor ownership, forced revocation, hot-unplug and final Drop limitations. |
| [AURORA Keyboard Event Contract](AURORA/11-KEYBOARD-EVENT-CONTRACT.md) | Separates physical key identity, layout-resolved meaning, modifier/lock state and keyboard event lifecycle. |
| [Input Event Coverage](INPUT-EVENT-COVERAGE.md) | Source/API coverage; not hardware proof. |
| [Touchpad Compatibility](TOUCHPAD-COMPATIBILITY.md) | Touchpad transport and feature compatibility. |
| [Display Intelligence](DISPLAY-INTELLIGENCE.md) | Display capability discovery and mode selection. |
| [Desktop Rendering and Media Pipeline](DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md) | Rendering, assets and media handoff. |
| [Screen Capture and Recording](SCREEN-CAPTURE-AND-RECORDING.md) | Capture authorization and media pipeline. |
| [Desktop Items and Stacks](DESKTOP-ITEMS-AND-STACKS.md) | Desktop item and stack behavior. |

The compositor implementation was removed on 25 December 2026. Documents describing its former internal modules, adapters or rendering pipeline are historical until rewritten against the current service architecture. The empty compositor crate is not a running implementation.

## Shared APIs, services, identity and security

Use the scoped service documents for Clipboard, notifications, power, color, storage, text, fonts, media, security, settings and application integration. Their presence does not imply end-to-end integration; use the status vocabulary in the root roadmap.

## Documentation rules

- Keep one authoritative document per architectural decision.
- Distinguish current implementation, target design and historical evidence.
- Link to the canonical contract rather than duplicating it.
- Update links when documents are moved or retired.
- Tie build, CI, test and hardware claims to exact revisions and observed evidence.
- Keep English and Italian editions aligned where both exist.
