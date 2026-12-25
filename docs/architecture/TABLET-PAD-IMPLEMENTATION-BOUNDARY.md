<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Tablet Pad implementation boundary
# AureaOS — Confine di implementazione Tablet Pad

- Status: source audit and implementation design; not yet implemented.
- Base: AureaOS main, legacy compositor backend fork revision `de538167e1b59220bb46b7c934cc7dec4148d82a`.
- Validation: no build, tests, CI, ISO or hardware test performed.

## 1. Audit result

AureaOS already detects pad-only devices and defines a product-level sample enum, but it does not receive pad events and does not advertise a Wayland pad object. The current state is inventory-only, not functional pad support.

The pinned legacy compositor backend fork confirms the missing seam:

- `src/backend/input/mod.rs` defines `DeviceCapability::TabletPad` and tablet-tool traits, but no pad event traits or pad variants in the normalized input event model.
- `src/backend/libinput/mod.rs` maps the libinput TabletPad capability into the AureaOS normalized capability model.
- `src/backend/libinput/tablet.rs` adapts tablet-tool events only. There is no pad event adapter.
- `src/wayland/tablet_manager/mod.rs` creates and delegates manager, seat, tablet and tool resources. It has no pad resource, group, ring or strip resource/delegation.
- Consequently, adding only a libinput event variant would still leave clients without the `zwp_tablet_pad_v2` lifecycle and event stream.

## 2. AureaOS file map

| File | Current responsibility | Required next responsibility |
|---|---|---|
| `src/input/providers/pen.rs` | Defines `PenSample`, `PenAxes` and `TabletPadSample` | Keep as a backend-neutral event vocabulary. Extend samples only for real protocol semantics (for example frame, mode switch and dial), never with legacy compositor backend resource types. |
| `src/input/pointing/tablet.rs` | Classifies pen and pad-only devices | Keep classification. Do not equate detection with operational support. |
| `src/input/pointing/discovery.rs` | Creates shared device descriptors | Keep hardware identity and observed capability reporting here; do not infer button/ring counts from product names. |
| `src/server/input/dispatch.rs` | Filters queued stale events and dispatches normalized legacy compositor backend events | Add only the narrow pad-event-to-AureaOS-provider adapter after the backend exposes verified pad events. Keep session-active and registered-device guards. |
| `src/compositor/tablet.rs` | Owns pen policy and sends native tablet-tool events to legacy compositor backend's tablet seat | Keep pen logic here or in a dedicated tablet service. Add AureaOS pad policy separately; call a narrow legacy compositor backend protocol adapter for native Wayland delivery. |
| `src/compositor/*` (new tablet-pad service module) | No complete pad service exists | Own per-device pad inventory, stable control identities, active group/mode, user mappings, action routing, settings and disconnect cleanup. |
| `src/server/state/*` and Wayland initialization | Own server state and protocol delegation | Register the legacy compositor backend tablet manager extension only through the existing Wayland server integration; no parallel Wayland server or private socket. |

## 3. Ownership boundary

**AureaOS owns:**

- Stable physical device identity and product-facing pad descriptors.
- Button/ring/strip/dial mapping profiles and persistence.
- Group/mode policy and the meaning of each configured action.
- Authorization and routing of pad actions to AureaOS desktop services.
- Settings UI, OSD feedback policy, capability reporting and disconnect cleanup.
- Backend-neutral samples and service APIs.

**legacy compositor backend remains responsible for generic mechanisms:**

- Receiving libinput pad events and exposing them through its backend event abstraction.
- Creating and maintaining the standard Wayland tablet-v2 pad resources.
- Sending protocol initialization, frame, button, ring, strip, dial, enter/leave, mode and removal events.
- Validating protocol resource lifetimes and client requests.

**The adapter boundary:**

- Converts a legacy compositor backend/libinput event into an AureaOS sample with physical device ID, group/control index, timestamp and event semantics.
- Sends the corresponding native tablet-v2 event through legacy compositor backend's pad handle.
- Does not own user mappings or desktop action policy.

This avoids both extremes: AureaOS does not surrender its unique pad service to legacy compositor backend, and it does not reimplement the standard Wayland protocol.

## 4. Required end-to-end capability

The implementation must cover more than three raw event types. The tablet-v2 protocol describes a pad as one or more groups; groups announce buttons, rings, strips, supported modes and (protocol version 2) dials. Clients need the initial descriptive event burst and its completion markers before normal input.

Minimum protocol lifecycle:

1. Pad appears on the tablet seat and is associated with its tablet.
2. Pad announces one or more groups.
3. Each group announces its physical button indices, rings, strips, supported modes and supported dials.
4. Group and pad initialization sequences terminate with their respective `done` events.
5. Pad focus enters/leaves a surface; current group modes are reported.
6. Physical button transitions and ring/strip/dial samples are delivered with the required frame boundaries and source semantics.
7. Mode changes are delivered with serial/time information; feedback requests are handled safely.
8. Device removal emits the protocol removal lifecycle, releases any held controls and destroys or invalidates dependent resources.

Do not advertise a pad as fully supported until all capabilities actually present on the hardware have a correct lifecycle. If an initial increment supports only buttons, its advertised protocol description must not claim rings or strips.

## 5. Implementation sequence

### Phase A — legacy compositor backend backend seam

In the pinned fork, add the minimum generic event abstractions for the libinput pad event families exposed by the exact `input` crate version. Preserve device identity, timestamp, group/control index, state/value, source and frame semantics. Add normalized `InputEvent` variants and map them in the libinput backend. Do not modify AureaOS product policy in this phase.

### Phase B — legacy compositor backend Wayland tablet-v2 pad support

Extend the existing `wayland/tablet_manager` and tablet-seat lifecycle with pad, group, ring, strip and dial resources as supported by the pinned protocol version. Preserve the existing manager/seat architecture and delegation macros. Handle initialization ordering, focus, mode changes, feedback requests, frame delivery and removal. Do not add a second global or private protocol.

### Phase C — AureaOS tablet-pad service

Create a dedicated AureaOS-owned service module. It consumes backend-neutral samples, tracks held controls per physical source, applies per-device mappings and group/mode profiles, routes approved actions, and clears all state on disconnect or session pause. The service must not import legacy compositor backend types.

### Phase D — narrow server adapter and settings

Connect the new backend variants in `server/input/dispatch.rs` to the AureaOS service and native Wayland pad handle. Expose only observed capabilities and real control counts to Settings. Add user-facing mapping and OSD feedback after the service contract is stable.

### Phase E — verification (deferred)

Only after the video block is declared complete: validate event ordering, multiple pads, multiple groups, mode changes, held-button release on disconnect, pad removal while focused, session pause/resume, and real hardware interoperability with Wayland tablet clients. Until then, do not run builds or tests.

## 6. Explicit non-goals

- Do not replace legacy compositor backend.
- Do not create an AureaOS-specific tablet protocol or socket.
- Do not duplicate the Wayland tablet-v2 server in AureaOS.
- Do not claim support based only on `DeviceCapability::TabletPad` or `TabletPadSample`.
- Do not guess physical button/ring/strip counts.
- Do not start a parallel test/build effort before the video block is complete.

## 7. Source references

AureaOS source files listed in section 2 are the inspected main-branch files. The pinned legacy compositor backend files inspected are:

- `src/backend/input/mod.rs`
- `src/backend/libinput/mod.rs`
- `src/backend/libinput/tablet.rs`
- `src/wayland/tablet_manager/mod.rs`

The protocol lifecycle must follow the versioned Wayland tablet-v2 specification and the exact protocol bindings used by the fork. This design does not assume that upstream legacy compositor backend already implements pad support.


## 8. Verified backend dependency capability (follow-up audit)

The exact dependency chain has now been checked against AureaOS `Cargo.lock` and the legacy compositor backend fork manifest:

- AureaOS resolves `input = 0.9.1`.
- legacy compositor backend declares `input = 0.9.0` with `default-features = false` and feature `libinput_1_19`; Cargo resolves the compatible locked 0.9.1 release.
- The `libinput_1_19` feature includes the earlier `libinput_1_15` feature, which gates the tablet-pad event family in the Rust bindings.
- The resolved binding family includes pad Button, Ring, Strip and Key events. Dial is gated by libinput 1.26 in newer bindings and is not part of this pinned 1.19 integration.
- The pinned legacy compositor backend fork already maps `DeviceCapability::TabletPad`, but its `InputBackend` trait has no associated pad event types, its normalized `InputEvent` enum has no pad variants, and its libinput event loop matches `libinput::Event::Tablet` only. It never dispatches `libinput::Event::TabletPad`.
- The existing Wayland protocol dependency resolves to `wayland-protocols 0.32.13`; its server bindings include the tablet-v2 pad, group, ring, strip and dial resources. The protocol bindings are therefore available without introducing another Wayland dependency.

### Consequence for the patch

The first legacy compositor backend patch can be limited to the backend abstraction and libinput adapter for the API actually enabled by the pinned dependency: button, ring, strip and key. Do not add a dial backend event to this revision. The Wayland pad implementation must still be a separate, complete follow-up in the existing tablet manager; protocol bindings being generated does not mean legacy compositor backend already manages those resources.

AureaOS must extend its neutral pad sample vocabulary to represent the real key event separately from a sequential pad button, and preserve the mode carried by pad events. Ring and strip samples must also preserve source/termination semantics (including the libinput terminating value) instead of silently clamping or converting it into an ordinary position. Device/group topology must come from libinput's reported mode-group metadata, not guessed counts or product-name heuristics.

This is a source/dependency audit only. No source code was changed in the legacy compositor backend fork and no build or test was run.


## 9. AureaOS neutral sample contract added

The provider vocabulary in `Aurea-Platform/aurea-compositor/src/input/providers/pen.rs` now distinguishes:

- Sequential physical pad buttons from semantic Linux input keys.
- Ring and strip source (`Unknown` / `Finger`).
- Mode-group index and event-time mode for each control event.
- Original microsecond event timestamp.
- The raw ring/strip position, including libinput's `-1.0` interaction-termination value. Consumers must not clamp this sentinel.

This is an AureaOS-owned, backend-neutral contract. It contains no legacy compositor backend or libinput types. It is intentionally only the semantic model: no backend event reaches it yet, and no Wayland pad resource is advertised yet.

The exact `input 0.9.1` binding source confirms that the Key event is gated by `libinput_1_15` (which is included by legacy compositor backend's enabled `libinput_1_19` feature), while Dial is gated by `libinput_1_26`. Button, Ring and Strip are available in the base tablet-pad event enum. This clarifies the earlier wording: it is the enabled feature chain, not a new 1.19-only key API, that makes Key available.
