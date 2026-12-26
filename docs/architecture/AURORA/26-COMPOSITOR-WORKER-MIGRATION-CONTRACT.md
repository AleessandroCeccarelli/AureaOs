<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Compositor Worker — Migration Boundary

**Status:** source-backed migration contract. This document narrows the next implementation seam; it does not authorize removal of legacy contracts before their consumers have migrated.

## 1. Verified current path

The current execution path is:

1. `components/aurea-desktop/src/main.rs` builds `DesktopCompositorFactory` and passes it to Shell.
2. `Aurea-Shell/aurea-shell/src/app.rs` constructs Shell controllers and receivers, packs them into `CompositorCreateInfo`, and starts the compositor worker.
3. `app/compositor_worker.rs` invokes `CompositorFactory::create`, transfers the optional trusted input-method UnixStream, waits for Shell readiness, then calls `CompositorService::run`.
4. The worker is the thread on which the compositor object is created and dispatched.
5. The new `aurea_compositor::service::WaylandCompositorService` owns one `CompositorEventLoop<WaylandCoreState>`, one Wayland server, persistent protocol state and the Wayland source registrations. It currently exposes `bind`, `socket_name` and `run_until`; it does not implement the legacy shared API traits.

The current Desktop factory imports `WaylandCompositorFactory` and wallpaper types that are not exported by the current compositor crate. This is a source-level integration gap. Do not mask it with placeholder aliases or an implementation that claims missing compositor features.

## 2. Legacy contract retirement

The following root declarations in `aurea-desktop-api/src/lib.rs` are transitional composition contracts:

- `CompositorFactory`
- `CompositorCreateInfo`
- `CompositorService`
- `ShutdownSignal`

Their replacement is not another constructor bundle or another general-purpose compositor trait. Retire each declaration only after its consumers have moved to the owning lifecycle/domain boundary.

The trusted input-method connection is a separate capability. It must not be hidden inside a replacement compositor options struct. Its authenticated producer, receiver, lifetime, revocation and failure behavior must be assigned to the Input Method/security boundary before the current one-shot handoff is removed.

## 3. Ownership that must remain separate

| Responsibility | Owner | Worker/composition interaction |
|---|---|---|
| Wayland display, listening socket and protocol dispatch | Wayland server/runtime | Construct and dispatch on compositor owner thread |
| One Calloop event loop and its source registrations | Compositor runtime | Domain adapters receive a narrow owner-thread registration boundary |
| libseat Seat and device registrations | One AureaSession | Construct and use on the same owner thread; never send Seat across threads |
| Session Disable/Enable orchestration | Desktop composition coordinator | Dispatch Session, release the mutable Session borrow, then coordinate participants |
| DRM/KMS, output generations, framebuffer ownership | Display domain | Display adapter registers its source on the compositor loop and owns its teardown |
| Input devices and normalized input policy | Input domain | Input adapter registers its source on the same loop and owns device teardown |
| Dock, launcher, applications, clipboard, text and tiling policy | Their domain services | Shell consumes semantic state/commands; these controllers are not compositor constructor dependencies |

The compositor must not depend on `aurea-session`, `aurea-display`, Shell or the broad desktop API crate merely to become the composition root.

## 4. Required narrow seam

The Desktop composition root must be able to assemble the runtime on the existing worker thread without taking ownership of domain internals. The runtime must provide a controlled way for composition-owned adapters to:

1. register a readiness source on the one existing Calloop loop;
2. retain an opaque registration identity;
3. explicitly unregister that identity on the owner thread;
4. guarantee all remaining domain registrations are removed before the loop/runtime is destroyed;
5. preserve callback error propagation through dispatch;
6. prevent registration after shutdown has begun.

Do not expose a freely storable raw `LoopHandle` as a cross-thread capability. Do not create a second Calloop loop. Do not let a registration token silently outlive the source descriptor or its domain owner.

The exact Rust API for this seam must be checked against Calloop 0.14.5 before implementation. This document intentionally does not invent generic callback signatures or assume token traits.

## 5. Migration sequence

1. **Runtime registration seam:** add the smallest owner-thread source-registration facility to `WaylandCompositorService`, with explicit identity, removal and shutdown accounting. Keep Wayland's own listener/display tokens under the service's ownership.
2. **Worker lifecycle handoff:** change the worker so the concrete runtime is created on that thread and the composition-owned setup runs before readiness is announced. Preserve the existing start barrier and guaranteed join/shutdown behavior until the replacement path is complete.
3. **Session composition:** construct exactly one `AureaSession` on that same thread, reuse `AureaSession::create_event_source()`, and dispatch it through the runtime registration seam. Keep Session callback dispatch separate from participant callbacks and keep Disable acknowledgement explicit.
4. **Domain participants:** add Input and Display only when each has a concrete source-removal, descriptor-release and partial-failure contract. Display remains owner of its KMS manager, generations and framebuffer guards.
5. **Shell/domain migration:** remove each `CompositorCreateInfo` field from compositor construction only after its owning service contract and Shell-facing semantic path exist. Do not mechanically instantiate one service per field.
6. **Legacy retirement:** delete the four transitional root declarations and obsolete worker/factory adapters only when repository source search confirms no remaining consumers.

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
- `Aurea-APIs/aurea-desktop-api/src/lib.rs`
- `Aurea-Platform/aurea-compositor/src/service/runtime.rs`
- `Aurea-Platform/aurea-compositor/src/event_loop.rs`
- `Aurea-Platform/aurea-compositor/src/wayland.rs`
- `Aurea-Platform/aurea-session/src/session.rs`
- `docs/architecture/AURORA/09-SHARED-API-INVENTORY.md`

No source implementation, build, test, CI, ISO or hardware validation is performed by this contract.
