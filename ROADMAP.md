<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Roadmap

This is the current project plan, not a release schedule. Implementation status is stated conservatively and must be confirmed from the current source tree. No build, test, CI, ISO or hardware result is implied unless explicitly recorded against an exact revision.

## Project baseline — 25 December 2026

AureaOS is being rebuilt around first-party Rust services and standard Linux/Wayland interfaces. Fedora is the platform foundation for the kernel, firmware, drivers, Mesa and established system infrastructure. AureaOS owns desktop behavior, service policy, APIs, shell, compositor and product experience.

The previous compositor implementation was removed because it did not provide a reliable, compiling foundation for the new architecture. The current `Aurea-Platform/aurea-compositor` crate is an empty architectural boundary: it has no implementation dependencies and does not provide a running Wayland compositor. This is intentional. No old compositor implementation is being preserved or incrementally repaired.

The repository still contains independent service crates and application components. Their presence does not mean they are all integrated into a working desktop session. The source must be inventoried before assigning implementation-complete status.

## Non-negotiable engineering rules

- Work only on `main`; never create alternative branches.
- Rust is the implementation language for AureaOS services. Do not introduce C++ or language bridges into the Rust workspace.
- AureaOS owns its domain models, state, policy and lifecycle. Use maintained Linux interfaces and public standards at narrow platform boundaries.
- Wayland is the desktop protocol. Do not add X11 or Xwayland.
- Keep services modular: one responsibility per file, small contracts, one authoritative owner for each state and lifecycle.
- Do not recreate a third-party compositor framework under AureaOS names. Implement only product-required behavior.
- Do not run builds, tests, CI, ISO creation or hardware campaigns during the architecture reconstruction. Verification is a later, explicitly authorized phase.
- Documentation must distinguish code present, integrated behavior, verified behavior and planned work.

## Current repository baseline

| Area | Current state |
|---|---|
| Compositor | Native owner-thread Wayland runtime, focused bridges and a renderer-neutral scene publisher are present. Mapped toplevels and active subsurface trees produce scene nodes with committed scale/transform metadata; popup/Shell production, renderer and complete presentation remain open. |
| Wayland | AureaOS-owned server and modular surface, seat, output, SHM, xdg-shell, data-device and resource-lifecycle code are present. Full desktop integration and interoperability qualification remain open. |
| DRM/KMS | AureaOS display and KMS services contain topology, presentation, recovery and resource-retirement implementations. End-to-end scene rendering and presentation are not connected. |
| Input | Hardware-neutral Aurea Input and Linux input adapter crates exist. The Linux adapter uses the Rust `input` crate for libinput integration; this is not a compositor framework dependency. |
| Session | Separate session service crate exists and declares libseat integration. |
| Windowing | Separate policy-oriented windowing crate exists and has a narrow toplevel lifecycle bridge in the compositor. Complete live scene and configure integration remain open. |
| Shell and desktop | Shell and Desktop composition remain in the workspace. Desktop composition owns a compositor worker and substantial Session/Display integration; complete Shell-to-scene/rendering integration remains open. |
| Shared services | Clipboard, notifications, power, storage, color, capture, text, fonts, media, security and Human Interfaces crates are present in the repository. Presence is not proof of end-to-end integration. |
| Build metadata | The root `Cargo.lock` is present. This roadmap does not claim that every workspace target has been built or verified. |

## Roadmap and sequence

### Phase 0 — Repository and architecture inventory

**Initial source-backed inventory created:** [Repository Inventory — 25 December 2026](docs/architecture/AUREAOS-REPOSITORY-INVENTORY-2026-12-25.md). Its compositor status was superseded by the [30 December addendum](docs/architecture/AUREAOS-REPOSITORY-INVENTORY-2026-12-30-ADDENDUM.md). Phase 0 remains open for the full repository ownership map. A narrowly scoped renderer-neutral scene foundation is now underway; renderer, buffer import and production presentation integration remain gated by the contracts and ordering below.

1. Inventory every workspace crate, source module, manifest, feature, public API and documentation contract.
2. Record each service's responsibility, authoritative state, lifecycle, consumers and platform dependencies.
3. Separate implemented source from connected production paths and from documentation-only proposals.
4. Identify references to deleted compositor APIs in consumers, image scripts, packaging and documentation.
5. Produce a dependency map and a list of concrete integration blockers.
6. Reconcile workspace manifests and documentation with current source without running builds or tests.

**Exit condition:** an agreed, source-backed inventory and dependency map. No guessed status labels.

### Phase 1 — Stable service contracts and ownership

1. Confirm the ownership model across Aurea Session, Input, Wayland, DRM, KMS, Windowing, Rendering and Shell.
2. Keep shared technology-neutral contracts in AureaOS API crates.
3. Ensure platform-specific types remain inside the narrow Linux adapter that owns them.
4. Define startup, readiness, shutdown, failure and resource-release contracts.
5. Remove duplicate state and undocumented cross-service reach-through.

**Exit condition:** each state and lifecycle has one owner; service boundaries and consumers are documented.

### Phase 2 — Input and session foundations

1. Complete session/device access, pause/resume and cleanup through Aurea Session.
2. Complete hardware-neutral input identity, capabilities, lifecycle and event contracts in Aurea Input.
3. Keep libinput/udev translation in the Linux input adapter.
4. Cover keyboards (physical identity and layout symbols separately), international layouts, modifiers, function/media keys, pointer, touch, gestures, pen and tablet pad.
5. Publish stable input events to Wayland and desktop consumers without leaking Linux backend types.

**Exit condition:** coherent service contracts and lifecycle; no claim of hardware verification at this stage.

### Phase 3 — Wayland protocol and surface ownership

1. Establish AureaOS ownership of the Wayland display, clients, resources, seats and protocol globals.
2. Implement the required standard protocols in focused modules.
3. Define committed surface/buffer state, subsurface ordering, popup relationships, damage and release semantics.
4. Keep protocol resource lifetime separate from window policy and rendering.
5. Preserve interoperability with ordinary Wayland clients; do not introduce a private replacement for an available standard.

**Exit condition:** protocol and surface contracts are defined and implemented in AureaOS-owned modules.

### Phase 4 — Display, KMS and rendering foundations

1. Inventory and consolidate output identity, connector discovery, mode selection and multi-monitor policy.
2. Make Aurea KMS the owner of atomic submission, page-flip correlation, buffer retirement, rollback and recovery.
3. Evolve the renderer-neutral scene representation in `aurea-compositor::scene` without leaking renderer handles into it.
4. Define buffer import and renderer resource ownership without leaking GPU or kernel handles into shared APIs.
5. Implement the selected EGL/GLES path as a focused renderer service, with explicit context and resource lifetimes.
6. Specify disable, hotplug, VT pause/resume, failed initialization and teardown ordering.

**Exit condition:** each display/rendering resource has one owner and a documented lifecycle; no end-to-end integration is claimed prematurely.

### Phase 5 — Native compositor reconstruction

1. Build the compositor as a small coordinator over the established AureaOS services.
2. Connect Wayland surfaces, Input, Windowing, scene composition and KMS presentation through explicit contracts.
3. Implement focus, stacking, popup lifecycle, workspace behavior, tiling and window transitions.
4. Integrate shell surfaces, panels, Dock, Launcher, OSD and notifications through standard Wayland roles and AureaOS APIs.
5. Keep the compositor free of duplicated service policy and generic framework abstractions.

**Exit condition:** a complete source-level compositor path with documented ownership and integration boundaries.

### Phase 6 — Desktop experience and system services

1. Finish Shell interaction, Dock, Launcher, context menus, Quick Settings and notification presentation.
2. Complete unified System Settings and keyboard/device configuration.
3. Integrate Clipboard, power, color, capture, storage, fonts, text and media through their public APIs.
4. Continue Aurea Terminal as a Wayland client of shared system services.
5. Advance first-party product applications: Wallet, Fides, Quaero, Store, Update and Time according to the product catalog.
6. Preserve Windows 11-inspired usability, Fluent symbols, coherent light/dark materials, localization and accessibility.

**Exit condition:** desktop features are connected to real services and status is recorded by capability, not by visual mock-up.

### Phase 7 — Verification and release qualification

This phase starts only after the architecture reconstruction is complete and explicitly authorized.

1. Restore and resolve the Cargo lockfile against the approved dependency policy.
2. Run focused formatting, static analysis and crate-level checks.
3. Run targeted protocol, lifecycle, resource-ownership and integration tests.
4. Build the desktop and ISO from a recorded commit.
5. Verify boot, login/session startup, input, display, multi-monitor, hotplug, suspend/resume and real Wayland clients on physical hardware.
6. Record exact commit, toolchain, package versions, artifact checksum and observed results.

**Exit condition:** reproducible evidence for the exact release candidate. A passing build alone is not hardware or release qualification.

## Product direction

Roma 1.0 aims to deliver a coherent AureaOS desktop rather than replacing every third-party application. The product direction includes a first-party Wayland desktop, Human Interfaces, Wallet, Fides file manager, Quaero search, Store, Update, Time backup/recovery, system settings and essential graphical administration. Third-party application delivery policy remains a separate explicit product decision.

## Status vocabulary

- **Present:** source or manifest exists in the current repository.
- **Implemented:** the required behavior is represented in source; integration may still be pending.
- **Integrated:** the production composition path connects the components.
- **Verified:** a named check was actually executed and its evidence is recorded.
- **Planned:** intended work with no claim of implementation.

Never promote a capability from one status to another based only on documentation or the existence of a crate.
