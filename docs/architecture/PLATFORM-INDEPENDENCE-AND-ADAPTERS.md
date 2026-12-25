<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Service Ownership and Platform Boundaries

**Status:** governing architecture principles.

## 1. Decision

AureaOS is built around its own product domains, service contracts and lifecycle ownership. It does not copy the internal structure of an external compositor or desktop framework.

For every AureaOS domain, define:
- responsibility and boundary;
- authoritative state and lifecycle;
- policy and security rules;
- public API and consumer contracts;
- required events and data flow;
- external integration required at the platform edge.

Choose Linux APIs and interoperable standards only after these responsibilities are clear.

## 2. Service ownership

| Domain | AureaOS owner | Responsibility |
|---|---|---|
| Input | Aurea Input | Device identity/capabilities, keyboard layouts, shortcuts, pointer, touch, gesture, pen and calibration policy. |
| Session and devices | Aurea Session | User session, seat access, device permissions, pause/resume, hotplug and cleanup. |
| Wayland | Aurea Wayland | Display, clients, resources, protocol globals and standard protocol lifecycle. |
| DRM | Aurea DRM | Device identity and inventory contracts. |
| KMS and display | Aurea KMS / Display Intelligence | Modeset, presentation, synchronization, mode policy and recovery. |
| Windowing | Aurea Windowing | Windows, workspaces, stacking, tiling and geometry policy. |
| Rendering | Aurea Renderer (to be reconstructed) | Graphics resources, scene consumption, frame lifecycle and presentation handoff. |
| Compositor | Aurea Compositor (to be reconstructed) | Coordination of Wayland surfaces, windowing, input, scene and display services. |
| Shell | Aurea Shell | Dock, Launcher, panels, OSD, notifications, Quick Settings and desktop interaction. |
| Shared APIs | Aurea APIs | Technology-neutral contracts consumed across services and applications. |

This table assigns intended ownership; it does not claim that every behavior is implemented or integrated.

## 3. External infrastructure

AureaOS may use maintained public infrastructure where it is the correct layer:
- Linux kernel, drivers, HID and evdev;
- libinput and udev for input and discovery;
- libseat for session/device access;
- DRM/KMS, GBM, EGL, Mesa and graphics APIs;
- Wayland protocol libraries and specifications;
- PipeWire and other explicitly selected Linux services.

These systems provide infrastructure, not AureaOS product policy. Linux-specific types remain inside narrow adapters and do not become shared domain models.

## 4. Service design rules

1. Domain first; library choice second.
2. One authoritative owner for each state and lifecycle.
3. Small semantic contracts with real consumers.
4. Dependencies point toward stable contracts, not implementation details.
5. Platform adapters remain at the edge.
6. File boundaries follow one responsibility; managers exist only for real coordinated lifecycles.
7. Do not create premature universal frameworks, registries or buses.
8. Reuse public standards rather than inventing private replacements.
9. Preserve required product behavior when removing obsolete implementations.
10. Do not create an internal clone of an external framework.

## 5. Current reconstruction state

The previous compositor implementation was removed on 25 December 2026. The current compositor crate is empty. The Wayland, DRM, KMS, Input, Session and Windowing crates remain separate in the repository, but their APIs, consumers and production integration require a source-backed inventory.

The next steps are:
1. inventory every service, manifest, public API and consumer;
2. map authoritative state and resource lifecycle;
3. identify concrete missing contracts and stale references;
4. agree service boundaries before implementing the compositor;
5. reconstruct in focused, dependency-ordered phases.

## 6. Completion criteria

A service integration is complete only when:
- manifests and resolved dependencies match the approved dependency policy;
- no shared API exposes platform handles or protocol resources;
- each service owns its state, policy, lifecycle and cleanup;
- production data flows use the documented AureaOS contracts;
- no duplicate temporary owner or hidden fallback remains;
- required Wayland client behavior is implemented;
- build, focused tests and hardware evidence are run and recorded in the later authorized verification phase.

## 7. Repository discipline

- Work only on `main`; do not create alternative branches.
- Read current file content and blob SHA before every modification.
- Do not use force push.
- Do not run builds, tests, CI or hardware verification during architecture reconstruction.
- Update implementation contracts and documentation together when ownership changes.

See the root [AureaOS Roadmap](../../ROADMAP.md) for phase order and acceptance conditions.
