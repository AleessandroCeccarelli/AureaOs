# SPDX-License-Identifier: GPL-3.0-or-later

# AureaOS — Comparative Input Backend Study

**Data:** 21 December 2026  
**Status:** source-level architectural study; no upstream code copied  
**Scope:** mouse, touchpad, touchscreen, tablet tool and tablet pad

## Purpose

This document records reusable architectural lessons from public Linux/Wayland projects. The goal is not to reproduce their implementation, but to identify proven boundaries, lifecycle rules and missing capabilities that should inform Aurea Input.

The reviewed sources are public project source files and documentation. This is not a claim that every behavior has been tested on AureaOS hardware.

## Projects and what they teach us

### libinput — device semantics and hardware quirks

Reference: https://wayland.freedesktop.org/libinput/doc/latest/

libinput is the device interpretation layer, not a desktop policy engine. It exposes normalized input events and capabilities while handling device-specific behavior below the compositor. Its quirks mechanism allows targeted corrections for known hardware, but the quirk file format is an internal interface and is not a stable AureaOS settings format.

AureaOS decisions:
- Keep libinput as the initial Linux input backend; do not write replacement mouse/touchpad drivers.
- Query live capabilities and preserve raw event details needed by higher layers.
- Treat quirks as backend compatibility data, not user preferences.
- Keep manufacturer profiles and user settings in separate stores.
- Never infer a live capability solely from a marketing name or static model database.

### COSMIC — Rust compositor event ownership

Reviewed:
- https://github.com/pop-os/cosmic-comp/blob/master/src/input/mod.rs
- https://github.com/pop-os/cosmic-comp/blob/master/src/backend/kms/mod.rs

The input module uses the typed AureaOS input event and provider interfaces, but keeps substantial compositor policy in a dedicated input area. It distinguishes input backend sources with an explicit backend identifier because device IDs are only unique within one backend instance. It maintains source-scoped suppression state for keys and buttons, and clears that state when a source is removed. Device add/remove updates seat membership and tablet-tool registration.

AureaOS decisions:
- Device identity must include backend/session namespace; a backend-local ID alone is not globally unique.
- Suppressed or latched physical input must be keyed by source and device, then cleared on disconnect.
- Keep event decoding separate from policy decisions and Wayland delivery.
- Keep seat assignment and protocol delivery in the legacy compositor backend adapter, not in the hardware-neutral core.
- Treat COSMIC as an architectural reference, not as evidence that legacy compositor backend currently exposes every event family we need.

### Sway — explicit device, seat and tablet-pad lifecycle

Reviewed:
- https://github.com/swaywm/sway/blob/master/sway/input/input-manager.c
- https://github.com/swaywm/sway/blob/master/sway/input/tablet.c
- https://github.com/swaywm/sway/blob/master/include/sway/input/tablet.h

Sway has an input manager that applies and resets per-device configuration, configures device mappings against seats and revisits send-events state when outputs become available. Its tablet implementation keeps tablet, tool and pad state as distinct objects. Tablet-pad button, ring and strip events have separate listeners and are delivered only while the pad has a valid focused surface. Sway also pairs a pad with its tablet by comparing libinput device groups, rather than assuming that a pad and pen are the same device node.

AureaOS decisions:
- Keep device inventory, family-specific settings and seat/protocol delivery separate.
- Model pen tool and pad as distinct logical entities that may be associated through verified physical group identity.
- Preserve separate button, ring and strip event types and lifecycle.
- Focus and surface validity are protocol-layer concerns; do not put Wayland surfaces in the core.
- Reconcile output mappings and send-events policy when outputs change, with explicit behavior when a target is unavailable.

### wlroots — backend boundary

Reference: https://github.com/swaywm/wlroots

wlroots is useful as a reference for the boundary between backend event production and compositor-facing input events. It is not a Rust implementation and its APIs must not be copied as a design constraint. For AureaOS the important lesson is to keep Linux device access and event normalization behind an adapter boundary.

AureaOS decisions:
- Linux backend owns udev/libinput/evdev handles and translates them into typed Aurea events.
- Core managers consume typed events and stable Aurea identifiers, not backend handles.
- legacy compositor backend integration translates Aurea decisions into seat and protocol operations.

## Comparative capability map

| Concern | Existing upstream lesson | AureaOS target |
|---|---|---|
| Device discovery | udev/libinput lifecycle | DeviceManager + Linux backend |
| Backend-scoped identity | COSMIC backend ID | composite source/device identity |
| Mouse motion/buttons/axes | libinput normalized events | MouseManager; preserve raw physical codes |
| Touchpad behavior | libinput capabilities and quirks | TouchpadManager; capability-aware settings |
| Touch contacts | typed touch events and seat routing | TouchscreenManager + legacy compositor backend adapter |
| Pen tool | separate tablet/tool lifecycle | TabletManager/PenManager |
| Pad buttons/ring/strip | distinct Sway event listeners | native typed pad event path |
| Pad-to-tablet pairing | libinput device group | verified group association service |
| Focus and protocol delivery | compositor/seat responsibility | legacy compositor backendAdapter only |
| Hot-unplug | explicit cleanup and reset | lifecycle transaction and stale-event rejection |
| Output mapping | reconfigure when outputs change | MappingManager with explicit unavailable state |

## Current AureaOS baseline found in the repository

The repository already has substantial input work. This study must not create a parallel implementation.

- `PointerManager` owns pointing-device inventory, settings, persistent profile stores, gesture state and physical button bookkeeping.
- Mouse, touchpad and touchscreen providers already define normalized sample types.
- Device removal already clears gesture ownership, touch contacts, pressed-button state, per-device settings and retained backend state in a deliberate order.
- Device IDs derived from kernel input sysnames are session/runtime identifiers; persistent settings must use a stable physical identity.
- Touchscreen calibration and monitor assignment have durable profile support, subject to stable identity evidence.
- Tablet-tool routing exists, but the legacy compositor backend event surface documented in `INPUT-EVENT-COVERAGE.md` does not expose TabletPad button/ring/strip events.
- Mouse auxiliary-button observation and mapping exist, while advanced vendor functions are not assumed unless the backend exposes them.

These statements describe source/documentation state, not proof of end-to-end hardware operation.

## Gap and migration decisions

### P0 — identity and lifecycle contract
1. Define one backend-independent device identity containing backend/session namespace, runtime ID and optional stable physical identity.
2. Centralize add, reclassify, suspend/resume and remove transitions in DeviceManager.
3. Make removal cleanup ordered and idempotent; reject queued events from removed generations.
4. Keep stable identity out of transient kernel event-node numbering.

### P1 — typed event contract
1. Define distinct Aurea event types for mouse, touchpad gestures, touchscreen contacts, tablet tool and tablet pad controls.
2. Preserve timestamp, source, device, physical code, state, value and frame boundaries where relevant.
3. Do not flatten pad ring/strip into generic scroll or pen buttons into pad buttons.
4. Keep native Wayland delivery in the legacy compositor backend adapter.

### P2 — vendor and model metadata
1. Add profile adapters only for verified schemas and formats.
2. Keep HID report descriptors, libwacom `.tablet` definitions, libratbag `.device` definitions, libinput quirks and vendor XML as distinct formats.
3. Record provenance, schema/version, license and hash.
4. Treat metadata as enrichment; live backend capability remains authoritative.

### P3 — Tablet Pad event path
1. Confirm the exact legacy compositor backend revision and re-exported input crate event surface.
2. If no supported pad events exist, choose between an upstream legacy compositor backend contribution or a narrowly scoped, separately verified libinput event adapter.
3. Do not patch/fork blindly and do not advertise pad controls before the event, focus, lifecycle and protocol paths are complete.
4. Pair pad and pen only with reliable physical grouping evidence.

## Source and licensing discipline

This study uses upstream behavior as architectural evidence. No upstream source implementation is copied into AureaOS by this document.

If a future change reuses code rather than independently implementing the behavior, it must first:
- identify the exact source file and revision;
- inspect the applicable license and notices;
- document modifications and preserve required attribution/notices;
- confirm compatibility with the destination crate's license and distribution model.

Documentation, behavior and architecture can inform an independent implementation, but source code reuse is a separate licensing decision. Manufacturer data files also need provenance and redistribution-license review.

## Immediate implementation order

1. Audit the existing input module and map each current type/store/manager to the target crate; identify actual legacy compositor backend-only imports.
2. Extract the smallest hardware-neutral contract first: device identity, capability snapshot, typed event envelope and lifecycle messages.
3. Move existing manager logic without changing behavior; avoid introducing empty placeholder modules.
4. Keep the current compositor event path as the adapter until all call sites are migrated.
5. Address Tablet Pad support as a separate capability gap, not as part of the generic migration.
6. Only after the extraction is structurally complete, validate compile, tests and real hardware per device family.

## Primary references

- libinput documentation: https://wayland.freedesktop.org/libinput/doc/latest/
- libinput device quirks: https://wayland.freedesktop.org/libinput/doc/latest/device-quirks.html
- COSMIC input module: https://github.com/pop-os/cosmic-comp/blob/master/src/input/mod.rs
- COSMIC KMS backend: https://github.com/pop-os/cosmic-comp/blob/master/src/backend/kms/mod.rs
- Sway input manager: https://github.com/swaywm/sway/blob/master/sway/input/input-manager.c
- Sway tablet implementation: https://github.com/swaywm/sway/blob/master/sway/input/tablet.c
- Sway tablet structures: https://github.com/swaywm/sway/blob/master/include/sway/input/tablet.h
- wlroots: https://github.com/swaywm/wlroots
