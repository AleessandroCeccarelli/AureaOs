<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Keyboard Manager — Aggregate Contract and Ownership

**Status:** partial seat-ownership transfer implemented; aggregate facade, device projection and runtime wiring remain incomplete.
**Reviewed revision:** `4cdbe783052a4d5c95e94c86297e933339a574c9`.
**Scope:** the neutral Keyboard domain, its Linux adapter, and the composition boundary.

## 1. Decision

Keyboard is one subdomain of Input. It needs one stable aggregate entry point, but it must not become a second owner for state already held by specialized services.

The future `KeyboardManager` is the domain-level coordination facade. It coordinates the existing keyboard capabilities and provides a stable boundary to composition and presentation clients. It does not replace the specialized layout service, seat state, identification assistant, or Linux runtime.

The aggregate is not a universal input manager. Mouse, touchpad, touchscreen, tablet, text input, shortcut authorization and session device access remain separate domains.

## 2. Current source-backed components

| Component | Current owner | State / responsibility |
|---|---|---|
| Public semantic types | `aurea-desktop-api::input::keyboard` | Physical identity, semantic key meaning, modifiers, keyboard event, profile and layout contracts |
| Layout selection | `aurea-input::keyboard::layout::KeyboardLayoutService` | Available catalogue, active seat layout, pending requests and acknowledgements |
| Logical key ownership | `aurea-input::keyboard::seat::KeyboardSeatManager` | Sole public owner of the private `KeyboardSeatState`; physical-key ownership by `DeviceInstanceId`, duplicate-key aggregation and final releases |
| Identification flow | `aurea-input::keyboard::identification::KeyboardIdentificationAssistant` | One transient prompt and its generation-scoped target |
| Native key translation | `aurea-input-linux::keyboard::key_registry` | evdev-to-neutral identity mapping and per-generation unmapped tokens |
| Linux seat transition routing | `aurea-input-linux::keyboard::seat_router::LinuxKeyboardSeatRouter` | Registry + neutral seat aggregation + evdev keycode needed for XKB actions |
| XKB state and compilation | `aurea-input-linux::keyboard::xkb` | Linux keymap compilation, semantic modifier state and key interpretation |
| Ordered event consumer | `aurea-input-linux::keyboard::event_processor::LinuxKeyboardEventProcessor` | Device-generation admission, ordered transitions, one seat XKB state, semantic event projection and keyboard suspend/resume boundary |
| Layout runtime | `aurea-input-linux::keyboard::layout_runtime::LinuxKeyboardLayoutRuntime` | FIFO layout application against a quiescent seat and XKB replacement |
| Keyboard presentation | Shell / Human Interfaces | Settings, prompts, device labels and user interaction |
| Native device/session access | Linux Input and Session owners | libinput, Calloop source, session descriptors and device teardown |

The `KeyboardDeviceProfile` and `KeyboardFeature` public values describe verified metadata. A complete generation-safe keyboard profile inventory/registry is not established by the current reviewed source and must not be implied by the existence of those value types.

## 3. Aggregate responsibilities

The future aggregate facade is responsible for:

1. Exposing one coherent keyboard-domain entry point to the composition root.
2. Coordinating layout selection, identification and keyboard profile operations through their existing owners.
3. Defining the logical seat boundary and exposing a consistent read-only state snapshot to consumers.
4. Preserving `DeviceInstanceId` lineage at every connection-scoped operation.
5. Defining the ordering between device lifecycle, key events, layout application and suspend/resume.
6. Returning explicit operation outcomes; it must not report a layout as active before the Linux adapter acknowledges successful keymap application.
7. Exposing domain-facing settings/state projections without making Shell a state owner.
8. Providing narrow participation hooks for the Session coordinator, while leaving actual libinput and descriptor teardown with Linux Input.

The aggregate coordinates these responsibilities; it must not keep shadow copies of their state.

## 4. Explicit non-responsibilities

The aggregate must not:

- own or construct libinput, udev, Calloop, libseat, file descriptors or Linux device handles;
- compile XKB keymaps, translate evdev codes or call native XKB functions;
- own a second copy of `KeyboardSeatState`, held keys, modifier state or active layout;
- publish a second authoritative keyboard event stream;
- turn the keyboard domain into a text-input/IME/compose service;
- execute shortcuts or authorize privileged/system actions;
- own Shell widgets, labels, dialogs or persistence storage;
- assume that every advertised keyboard feature is physically present;
- create background threads or introduce a second event loop.

## 5. Seat and layout policy

The first implementation is explicitly seat-wide:

- one logical keyboard seat;
- one active software layout;
- one authoritative XKB state and modifier state;
- all physical keyboards attached to that seat contribute to the same logical key ownership;
- duplicate physical keys are logically pressed once and released only after the final physical owner releases them.

Per-device layouts are not part of this contract. They require a separate design for independent XKB states, modifier ownership, duplicate-key arbitration, focus and event delivery. They must not be reintroduced as a dormant field or implicit behavior.

## 6. Execution and ordering contract

Keyboard state transitions are serialized on the owner execution context that consumes the ordered input envelopes. The current Linux event processor and layout runtime already require this serial ownership.

The current seat manager is now the sole public mutation boundary for logical key ownership. `KeyboardSeatState` is private to its module; platform adapters receive `&mut KeyboardSeatManager` and cannot construct or mutate a parallel state directly.

The future aggregate must preserve this order:

1. Accept a device generation only after its lifecycle-add transition.
2. Reject stale or inactive generations before they can mutate keyboard state.
3. Resolve native key input in the Linux adapter to a neutral physical identity (or a generation-scoped opaque unmapped identity).
4. Update logical seat ownership exactly once.
5. Mutate/read the seat XKB state only for the corresponding logical transition.
6. Produce the semantic keyboard event from the resulting XKB state and preserve the original envelope lineage.
7. Apply a requested layout only at a quiescent seat boundary; acknowledge success only after XKB replacement succeeds.
8. On suspend, close keyboard sample admission and reconcile held keys before the native session owner releases input resources.
9. On resume, rebuild the confirmed seat keymap and reopen sample admission only after successful restoration.

The aggregate must not reorder events or perform blocking work while holding the event-loop owner.

## 7. Dependency direction

```text
aurea-desktop-api::input::keyboard
              ^                  ^
              |                  |
       aurea-input          aurea-input-linux
    Keyboard aggregate     evdev / XKB adapter
    layout / seat /        ordered event consumer
    identification              |
              ^                  |
              |                  |
       Composition root --------+
              |
        Shell / UI clients
        (presentation only)

Aurea Session coordinator
    |
    +-- calls narrow lifecycle participation boundary
        owned by the Input platform runtime
```

The neutral aggregate may depend on the shared API and neutral Input services only. The Linux adapter may depend on the aggregate's neutral contracts and implement native translation/runtime behavior. The composition root assembles the two; neither Shell nor the Session coordinator becomes the keyboard policy owner.

## 8. Required integration boundary before implementation

The first ownership transfer is implemented: `KeyboardSeatManager` owns the only `KeyboardSeatState`, and `LinuxKeyboardSeatRouter` no longer owns seat state. `LinuxKeyboardEventProcessor` and `LinuxKeyboardLayoutRuntime` receive the same manager by reference. The internal state type is no longer exported, preventing callers from bypassing the manager's public mutation boundary.

This does not yet establish a production owner. The reviewed Desktop composition creates the layout service but does not construct `AureaSession`, `LinuxInputBackend`, `LinuxKeyboardEventProcessor` or `LinuxKeyboardLayoutRuntime`. The compositor's new owner-thread loop is not yet the runtime used by Desktop. Therefore the next work is not to invent an aggregate facade: first the Desktop/worker composition and Session/Input source lifetime must have a concrete owner-thread entry point.

The second integration seam is event delivery: `LinuxKeyboardEventProcessor` currently returns semantic envelopes to its caller and does not publish them. The future aggregate must not invent a channel until the real ordered consumer and its owner are identified.

The third seam is device inventory: the generic Input lifecycle manager owns device generations, while a complete keyboard-specific profile inventory is not yet present. The Keyboard aggregate may project keyboard devices only from verified lifecycle/capability data; it must not create a competing generation counter.

## 9. Implementation sequence

Complete the aggregate in this order, without skipping ahead:

1. **Completed:** transfer logical seat-state ownership to `KeyboardSeatManager`; Linux router retains native key translation and XKB action planning only.
2. **Blocked on composition:** identify the production owner-thread entry point and construct the single Session/Input lifecycle there. Do not wire Input into the legacy `CompositorCreateInfo` worker path.
3. Define the generation-safe keyboard device/profile projection using the existing Input lifecycle authority.
4. Define the aggregate facade over layout and identification without duplicating their state.
5. Define ordered event-consumer handoff and semantic event delivery against the actual composition owner.
6. Add the narrow Session participation boundary after the Input platform lifecycle owner is identified.
7. Implement the aggregate facade and connect one integration seam at a time, only after those contracts are concrete.

Do not combine all six steps into one large manager file. Keep the aggregate facade, device/profile inventory, seat ownership, event projection and platform adapter in separate modules with explicit contracts.

## 10. Validation boundary

This document records source-backed ownership and the target sequence. The neutral seat manager and its Linux borrowing boundary are implemented, but the aggregate manager, profile inventory, production runtime event delivery and Session participation are not.

No build, tests, CI, ISO or hardware validation was run for this architecture step.
