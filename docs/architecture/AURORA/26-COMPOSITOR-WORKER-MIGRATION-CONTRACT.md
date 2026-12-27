<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Compositor Worker — Migration Boundary

**Status:** source-backed migration contract. This document narrows the next implementation seam; it does not authorize removal of legacy contracts before their consumers have migrated.

## 1. Verified current path

The current execution path is:

1. `components/aurea-desktop/src/main.rs` builds `DesktopCompositorFactory` and passes it to Shell.
2. `Aurea-Shell/aurea-shell/src/app.rs` constructs Shell controllers and receivers, packs them into `CompositorCreateInfo`, and starts the compositor worker.
3. `app/compositor_worker.rs` runs the owner-thread entry closure; the closure constructs the current transitional service, publishes readiness, waits for Shell's start gate, then calls `CompositorService::run`.
4. The worker is the thread on which the compositor object is created and dispatched.
5. The new `aurea_compositor::service::WaylandCompositorService` owns one `CompositorEventLoop<WaylandCoreState>`, one Wayland server, persistent protocol state and the Wayland source registrations. It exposes `bind`, `socket_name`, `register_source`, `unregister_source`, `registered_source_count` and `run_until`; it does not implement the legacy shared API traits.

The current Desktop factory imports `WaylandCompositorFactory` and wallpaper types that are not exported by the current compositor crate. This is a source-level integration gap. Do not mask it with placeholder aliases or an implementation that claims missing compositor features.

## 2. Legacy contract retirement

The following root declarations in `aurea-desktop-api/src/lib.rs` are transitional composition contracts:

- `CompositorFactory`
- `CompositorCreateInfo`
- `CompositorService`
- `ShutdownSignal`

Their replacement is not another constructor bundle or another general-purpose compositor trait. Retire each declaration only after its consumers have moved to the owning lifecycle/domain boundary.

The former trusted input-method one-shot handoff has been retired after source-use audit. A future privileged endpoint requires an approved production consumer and its own authenticated producer, receiver, lifetime, revocation and failure contract; it is not a prerequisite for Desktop composition.

## 3. Ownership that must remain separate

| Responsibility | Owner | Worker/composition interaction |
|---|---|---|
| Wayland display, listening socket and protocol dispatch | Wayland server/runtime | Construct and dispatch on compositor owner thread |
| One Calloop event loop and its source registrations | Compositor runtime | Domain adapters register concrete sources through an opaque owner-thread API |
| libseat Seat and device registrations | One AureaSession | Construct and use on the same owner thread; never send Seat across threads |
| Session Disable/Enable orchestration | Desktop composition coordinator | Dispatch Session, release the mutable Session borrow, then coordinate participants |
| DRM/KMS, output generations, framebuffer ownership | Display domain | Display adapter registers its source on the compositor loop and owns its teardown |
| Input devices and normalized input policy | Input domain | Input adapter registers its source on the same loop and owns device teardown |
| Dock, launcher, applications, clipboard, text and tiling policy | Their domain services | Shell consumes semantic state/commands; these controllers are not compositor constructor dependencies |

The compositor must not depend on `aurea-session`, `aurea-display`, Shell or the broad desktop API crate merely to become the composition root.

## 4. Implemented narrow source-registration seam

The runtime exposes a controlled owner-thread API without returning a raw `LoopHandle`:

- `register_source(source, callback)` inserts a concrete Calloop `EventSource` into the one existing loop and returns an opaque `CompositorSourceId`.
- `source_control()` issues a cloneable, owner-thread-only `CompositorSourceControl`. A callback can capture this narrow capability to unregister another domain source during dispatch; it cannot transfer the capability to another thread.
- `unregister_source(id)` removes exactly the registration owned by this runtime. Unknown or already removed identities are reported rather than silently accepted.
- `registered_source_count()` reports the number of domain registrations still retained by the runtime.
- The internal registry stores Calloop `RegistrationToken` values and runtime-local IDs; domain code never sees or fabricates those tokens.
- Registration is rejected once shutdown closes the registry.
- Normal `run_until` exit, dispatch failure and service drop all close the registry and remove remaining domain sources before removing the Wayland listener/display registrations.
- The service owns registration tokens only. Each domain remains responsible for its device, descriptor, manager and partial-teardown semantics.

The implementation follows Calloop 0.14.5's concrete API: `LoopHandle::insert_source` accepts an `EventSource` and callback, while `RegistrationToken` is the handle's removal key. Callback return/error behavior belongs to the source contract. In particular, Calloop's `Generic` source uses `Result<PostAction, E>` as its callback return and forwards that result through dispatch. The service does not promise that arbitrary EventSource callback return values are errors.

## 5. Migration sequence

1. **Runtime registration seam — implemented:** add the smallest owner-thread source-registration facility to `WaylandCompositorService`, with explicit identity, removal and shutdown accounting. Keep Wayland's own listener/display tokens under the service's ownership.
2. **Worker lifecycle core — implemented, legacy adapter retained:** Shell's worker runner now accepts a runtime-independent owner-thread entry closure. The closure receives only `CompositorWorkerContext`, which provides readiness publication, the start barrier and shutdown observation. The runner catches panics around the complete entry point, publishes Shell shutdown on every return path and preserves join ownership in the caller. The current caller still adapts the legacy factory and `CompositorCreateInfo`; this adapter is deliberately not considered retired.
3. **Desktop-owned worker entry — implemented:** Shell exposes `run_with_compositor_entry` and the lifecycle-only `CompositorWorkerContext`. The Desktop composition root now supplies a concrete entry that constructs `WaylandCompositorService` on the existing worker, publishes the actual bound socket name, waits for the Shell start gate and dispatches that same runtime until shutdown. The stale Desktop compositor-factory adapter and unsupported wallpaper-renderer imports were retired; wallpaper preference persistence remains available but is not claimed as consumed by the transport-only runtime. The transitional `CompositorCreateInfo` is retained alive for the remaining domain migrations.
4. **Session owner and source registration — implemented, participant coordination partial:** Desktop now depends directly on `aurea-session` and Calloop, creates exactly one `AureaSession` on the compositor worker after the Shell start gate, reuses `create_event_source()`, and registers it through `WaylandCompositorService::register_source()`. The callback performs Session dispatch, releases the mutable borrow, then handles queued transitions. Because this composition currently constructs no Input or Display consumer and opens no SessionDevice, the live participant inventory is empty; Disable acknowledgement is immediate only for that explicitly empty inventory. The Session source is removed by the runtime's guaranteed source cleanup before `SessionOwner::close()` closes remaining registrations. This is not yet a general participant coordinator and must be replaced/extended before any session-bound device consumer is constructed.
5. **Domain participants:** add Input and Display only when each has a concrete source-removal, descriptor-release and partial-failure contract. Display remains owner of its KMS manager, generations and framebuffer guards.
6. **Shell/domain migration:** remove each `CompositorCreateInfo` field from compositor construction only after its owning service contract and Shell-facing semantic path exist. Do not mechanically instantiate one service per field.
7. **Legacy retirement:** delete the four transitional root declarations and obsolete worker/factory adapters only when repository source search confirms no remaining consumers.

## 6. Explicit exclusions

- No new mega-struct, universal service manager, global device registry or generic event bus.
- No Session dependency in `aurea-compositor`.
- No Seat inside `Arc<Mutex<_>>` and no cross-thread Seat transfer.
- No Display or Input participant registration before teardown is complete.
- No fake wallpaper, renderer, input-method or windowing implementation to satisfy stale imports.
- No build, test, CI, ISO or hardware campaign during this reconstruction block.

## 7. Source evidence

The contract is based on the current source for:

- `components/aurea-desktop/src/main.rs`
- `components/aurea-desktop/src/compositor_factory.rs`
- `Aurea-Shell/aurea-shell/src/app.rs`
- `Aurea-Shell/aurea-shell/src/app/compositor_worker.rs`
- `Aurea-Shell/aurea-shell/src/app/worker_context.rs`
- `Aurea-APIs/aurea-desktop-api/src/lib.rs`
- `Aurea-Platform/aurea-compositor/src/service/runtime.rs`
- `Aurea-Platform/aurea-compositor/src/service/source_registry/`
- `Aurea-Platform/aurea-compositor/src/event_loop.rs`
- `Aurea-Platform/aurea-compositor/src/wayland.rs`
- `Aurea-Platform/aurea-session/src/session.rs`
- `docs/architecture/AURORA/09-SHARED-API-INVENTORY.md`

The implementation has been written to `main` but has not been compiled or tested. No build, test, CI, ISO or hardware validation is claimed.


## 8. Text insertion provider remains unimplemented

The modern bounded `TextInsertionController` and `TextInsertionReceiver` remain in the shared API. Shell uses the controller for Emoji Picker requests, but static source inspection found no production consumer of `TextInsertionReceiver`: it is still carried as a field of `CompositorCreateInfo`. Therefore requests currently have no native provider. Do not mark text insertion complete or remove the receiver until the native compositor owner-thread adapter drains requests, validates the live `TextTargetGeneration` against current keyboard focus and active text-input identity, and delivers through a real text-input-v3 resource in one event-loop turn.

The native Wayland server's `wl_seat` global currently advertises no input capabilities. `zwp_text_input_manager_v3` server-side protocol state is not implemented. The future provider must not route text through synthetic key events, clipboard fallback, or a stale Shell-side Active flag.

The next implementation seam is the compositor-owned text-input/focus model and the narrow receiver adapter on the existing `WaylandCompositorService` loop. Desktop worker migration remains pending; do not add a second event loop or a universal constructor bundle.


## 9. Legacy input-method handoff retired — 27 December 2026

The Shell private input-method-v2 compatibility client had no production caller for its direct text-commit helper and no production consumer of its availability snapshot. It was retired rather than implemented as a prerequisite for Desktop composition.

The source retirement removed the Shell client and runtime field, the one-shot UnixStream handoff, the worker-context stream capability, the `CompositorService::take_trusted_input_method_connection` hook, and the unused shared availability projection. `CompositorWorkerContext::signal_ready()` now publishes readiness alone after owner-thread setup.

This does not complete text insertion. `TextInsertionReceiver` remains a separate field of the transitional `CompositorCreateInfo` and still lacks a native compositor consumer. Its future provider must validate live focus/text-input identity and deliver through actual text-input-v3 resources. Do not add a private input-method-v2 endpoint as a substitute.


## 14. Aurea Session owner-thread source — implemented, 27 December 2026

The Desktop composition now attaches one Aurea Session to the already-existing
Wayland/Calloop worker without adding a second loop or a Session dependency to
the compositor crate.

- `composition/session/owner.rs` opens the authoritative Session, creates
  its owned Calloop readiness source and registers it through
  `WaylandCompositorService::register_source()`.
- `composition/session/coordinator/dispatch.rs` dispatches libseat under a
  short `RefCell` borrow, releases that borrow, then handles the queued
  transitions. The current Pause path acknowledges only because the current
  composition has no live Input/Display participant and opens no SessionDevice.
- `worker_entry.rs` creates the Session after the Shell start gate. On
  runtime exit, `run_until` removes all domain source callbacks before the
  owner closes remaining Session registrations.
- The Session and Calloop dependencies are declared directly by Desktop.
  No device is opened, no Input/Display participant is registered and no
  hardware capability is advertised.

This is the owner/source integration slice, not completion of the full
Session coordinator. Before adding any consumer that opens a SessionDevice,
the empty-inventory acknowledgement path must be replaced with concrete
participant quiescence, explicit outcomes and the separately reviewed
backend failure policy. Source inspection only; no build, test, CI, ISO or
hardware validation was performed.
