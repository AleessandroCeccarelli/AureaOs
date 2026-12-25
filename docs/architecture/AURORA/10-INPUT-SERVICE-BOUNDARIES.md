<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Input — service boundary inventory

**Date:** 25 December 2026  
**Status:** source-backed architecture review; no implementation migration authorized by this document.

## Scope and evidence

Reviewed the current `main` versions of:

- `Aurea-Platform/aurea-input/Cargo.toml` and `src/lib.rs`;
- `Aurea-Platform/aurea-input-linux/Cargo.toml` and `src/lib.rs`;
- the keyboard layout, identification and seat modules;
- the Linux backend, keyboard bootstrap, event ingress and normalizer;
- `Aurea-Shell/aurea-shell/Cargo.toml`;
- the existing `docs/architecture/AUREA-INPUT-ARCHITECTURE.md`;
- shared input contracts and legacy `CompositorCreateInfo` references.

This is static source inspection only. No build, test, CI, ISO or hardware validation was run.

## 1. Current crate boundary

### `aurea-input`: hardware-neutral policy and state

Manifest dependency: only `aurea-desktop-api`.

Its public facade currently exports focused managers and state services for:

- device/runtime identity, event sequencing and event clock;
- keyboard layout selection, keyboard identification and logical seat key aggregation;
- mouse, buttons, scroll, acceleration and shake detection;
- touchpad and gesture profiles;
- touchscreen contacts and calibration;
- tablet tools and pad state;
- absolute-device-to-output assignment and device lifecycle.

The crate root does not import libinput, udev, Calloop or Wayland. This is the correct direction for the neutral domain core.

Important nuance: the public API is not yet a single complete Input service facade. The current root exposes specialized managers, but the reviewed source does not establish one coordinator that owns bootstrap, backend registration, all device families, settings, event subscriptions and shutdown end-to-end. Do not invent a large `AureaInputManager` merely to make the crate look unified; first identify the real composition/lifecycle owner and keep specialized state in its focused modules.

### `aurea-input-linux`: Linux provider and platform adapter

Manifest dependencies include:

- `aurea-input` and `aurea-session`;
- Rust `input = 0.9.1` bindings with udev/libinput features;
- udev, Calloop, libc and supporting serialization/hash crates.

This `input` dependency is the Rust libinput binding, not Smithay and not a compositor framework. It is the current Linux hardware provider and should not be removed merely because Smithay was removed.

The crate owns direct libinput context creation, session-mediated device access, udev/device discovery, Calloop event-source integration, per-backend device generation tracking, event normalization, pointer acceleration/touchpad configuration, tablet-pad descriptors and XKB catalogue/keymap integration.

The Linux backend currently emits `InputEventEnvelope<LinuxInputMessage>`. The ingress assigns backend/device lineage and event sequence before forwarding normalized messages. Device add/remove lifecycle is ordered around the active generation; stale events without a current generation are rejected.

The Linux discovery adapter now classifies devices exposing libinput's `Keyboard` capability as `InputDeviceKind::Keyboard`, and combined keyboard-plus-pointer/touch/tablet devices as `Composite`. It adds the verified `StandardInputCapability::Keyboard` marker. This is a discovery correction only: consumer-control events, keyboard profile attachment and the new semantic `KeyboardEvent` delivery are not yet wired.

**Boundary defect to resolve later:** `LinuxInputBackend` is a Calloop `EventSource`, and its documentation says the consumer normalizes events before compositor policy. This is a legitimate Linux event-loop adapter, but the next architecture must specify which AURORA-owned service owns the event loop registration and how the neutral Input service receives events. Do not let the deleted compositor become an implicit owner again.

## 2. Keyboard ownership and current gap

### What is already AureaOS-owned

- `KeyboardLayoutService` owns the validated available-layout catalogue, active selection, pending changes and change/result subscriptions.
- It deliberately does not compile or apply XKB keymaps.
- `KeyboardIdentificationAssistant` owns the transient guided identification flow, asks for the key immediately right of the left Shift, ignores unrelated devices/releases, and does not retain the observed keystroke.
- `KeyboardSeatState` aggregates key ownership across physical keyboards and handles duplicate presses, unmatched releases and device removal.
- The Linux adapter loads and validates the installed XKB catalogue and creates the neutral layout service.
- XKB compilation, modifier snapshots, keysym conversion and validation are currently exported from `aurea-input-linux`.

### What is not yet cleanly separated

The keyboard seat currently stores opaque `u32` key codes documented as Linux input key codes. Its own documentation explicitly says XKB interpretation remains in the platform adapter until moved behind a platform-neutral event contract.

That means the requested invariant — physical key identity separate from layout-dependent symbols — is **not yet demonstrated as a complete public AureaOS contract**. The current code has a useful separation of layout selection from XKB mechanism, but the seat's physical key representation is still Linux-shaped.

The reviewed keyboard API module exposes layout, geometry identification, detection and shortcut contracts. It does not, by itself, prove a complete cross-platform keyboard event contract for:
- physical key identity independent of Linux evdev numbering;
- layout-resolved logical symbols/text;
- modifier and lock state snapshots/transitions;
- repeat configuration and repeat lifecycle;
- function, media and system key classification;
- multiple keyboards with independent layouts versus one shared logical seat.

These are contract gaps to map before moving code. Do not silently equate evdev keycodes, XKB keycodes, keysyms and Unicode characters; they represent different layers.

### XKB ownership

The current XKB catalogue/bootstrap/keymap compiler lives in `aurea-input-linux`. That is acceptable as a Linux implementation detail today, but the public keyboard service must remain the authority for user layout selection and settings. The target contract should describe the requested layout and application result without exposing XKB internals as the universal keyboard API.

A later platform adapter may compile the selected AureaOS layout through the installed Linux XKB data. It must report application success/failure back to `KeyboardLayoutService`; a requested layout must not be presented as active merely because the UI selected it. The service already models pending requests and completion results.

The detailed target keyboard event model is specified in [AURORA Keyboard Event Contract](11-KEYBOARD-EVENT-CONTRACT.md). That document is a proposal, not a claim of implemented behavior.\n\n## 3. Shell boundary

The current Shell manifest does not declare dependencies on either `aurea-input` or `aurea-input-linux`.

The shared legacy `CompositorCreateInfo` still transports these Shell-created receivers:
- touchpad settings commands;
- touchpad gesture profile commands;
- pointer settings commands;
- pen settings commands;
- touchscreen commands;
- desktop pointer behavior commands.

The Shell is therefore still coupled to the deleted compositor composition path for several input controls. The new Input crates are not yet shown as wired into Shell startup or AURORA runtime composition by the inspected manifests.

Target responsibility:

- Shell/Human Interfaces displays settings, prompts and status, and submits user intent.
- Input owns the authoritative device settings, identity, layout choice, capabilities and normalized device semantics.
- Linux backend discovers hardware, opens it through the session boundary, translates provider events and applies Linux-specific settings.
- Wayland/compositor consumes normalized input and performs seat/protocol delivery. It does not own device policy or become a second Input authority.

The keyboard-identification popup layout contract exists in the shared API, and the assistant produces presentation data. The actual Shell popup rendering/wiring was not established by this inspection; do not claim the flow is end-to-end complete.

## 4. Recommended ownership map

| Concern | Owner | Adapter/consumer |
|---|---|---|
| Physical device identity, capabilities and lifecycle | Input domain | Linux discovery/provider |
| Device-neutral normalized event model | Input contract/domain | Linux event normalizer |
| libinput context, udev discovery, device FDs and Calloop source | Linux Input backend | Session and AURORA runtime |
| Keyboard layout catalogue selection and user choice | Input domain | Shell settings UI |
| XKB catalogue loading and keymap compilation | Linux keyboard adapter | Input layout service result reporting |
| Physical keyboard identity and logical seat aggregation | Input domain | Linux physical-code mapping; Wayland seat delivery |
| Keyboard symbols/text and modifier interpretation | Explicit keyboard contract boundary to define | Platform keymap adapter and compositor keyboard protocol |
| Mouse/touchpad/tablet/touchscreen preferences and policy | Input domain | Shell settings + Linux capability/application adapter |
| Device-to-display mapping and calibration policy | Input domain, consuming Display identities | Display service + Linux/Wayland adapter |
| User-facing popup/settings presentation | Shell / Human Interfaces | Input contracts |
| Wayland seat and protocol event delivery | Wayland/Compositor service | Input event consumer |

## 5. Migration sequence

1. **Do not move files yet.** Finish the type-level inventory of keyboard event contracts and all six legacy Shell input command channels.
2. Define the device-neutral physical key identity and normalized keyboard event model. Keep physical identity separate from resolved symbol/text and modifier state.
3. Define per-device versus per-seat layout semantics explicitly. A single global selection and a per-device override must have unambiguous precedence and lifecycle.
4. Define the keyboard pipeline: physical event → identity/sequence → layout/keymap interpretation → modifier/lock state → logical seat transition → Wayland delivery. Specify repeat, hot-unplug and session suspend/resume behavior.
5. Establish the AURORA composition owner for `LinuxInputBackend`, its Calloop registration and session lifecycle. The backend must not be hidden inside Shell or resurrected inside the old compositor worker.
6. Replace each legacy `CompositorCreateInfo` input receiver with a narrow domain contract, migrating producer and consumer together.
7. Wire Shell only to Input public contracts for settings and status. Shell must not depend on libinput, udev or XKB implementation crates.
8. Remove legacy receivers and adapters only after their consumers are migrated and no source references remain.

No test/build/CI/ISO/hardware work is part of these steps until explicitly authorized.

## 6. Session device access ownership

The current Linux Input adapter's session-mediated descriptor and registration lifecycle is governed by [Aurea Session — Domain Device Access and Resource Ownership](26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md). In particular, a failed mutable borrow during libinput close must not be reported as a successful immediate registration close.

## 7. Open decisions — do not guess

- Whether keyboard layouts are per seat, per physical keyboard, or support both with an explicit policy.
- Whether a keyboard-specific layout override is part of the existing `KeyboardLayoutSelection.device_override` contract and how it is persisted.
- The canonical AureaOS physical key identifier and mapping provenance.
- The owner of lock/modifier state and how state is reconciled after device loss.
- How media/system keys are represented when the backend or hardware does not expose a standard mapping.
- Whether Calloop remains the chosen Linux platform event loop under AURORA, and which runtime service owns its registration.
- Whether the current shared input command types are domain contracts or transitional transport/controller types; inspect every consumer before extracting them.

## Conclusion

The core/backend split is directionally sound: `aurea-input` is neutral and `aurea-input-linux` contains Linux mechanisms. The most important unfinished work is not another folder split. It is completing the keyboard event contract, defining the runtime owner of the Linux event source, and migrating the Shell's legacy input channels off the deleted compositor composition bundle.

This review changed documentation only. No source code was modified and no validation campaign was run.
