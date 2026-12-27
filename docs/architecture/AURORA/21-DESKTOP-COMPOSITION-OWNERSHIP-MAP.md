<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Composition — Current Ownership Map

**Status:** source-backed inventory and boundary map. This document does not approve an implementation or introduce APIs.

## 1. Purpose

Keep the desktop composition modular. Each layer owns one category of responsibility; no single manager should absorb Shell presentation, service lifecycle, Linux session ownership and compositor resources.

## 2. Current source boundaries

| Area | Current source | Responsibility visible in source | Boundary |
|---|---|---|---|
| Process entry | `components/aurea-desktop/src/main.rs` | Diagnostics, preferences, keyboard-layout service selection, wallpaper setup, Shell invocation | Process entry and assembly of current desktop inputs |
| Desktop factory | `components/aurea-desktop/src/compositor_factory.rs` | Creates the compositor implementation supplied to Shell | Compositor construction adapter |
| Shell application | `Aurea-Shell/aurea-shell/src/app.rs` | Creates Shell controllers/services, starts compositor worker, coordinates readiness, starts Shell runtime and handles shutdown | Shell application lifecycle and presentation |
| Shell worker | `Aurea-Shell/aurea-shell/src/app/compositor_worker.rs` | Creates compositor on its owning thread, transfers private capability, waits for start signal and dispatches compositor | Compositor thread lifecycle |
| Shell readiness | `Aurea-Shell/aurea-shell/src/app/readiness.rs` | Waits for compositor initialization and joins the worker if initialization fails | Startup handshake only |
| Shell shutdown helper | `Aurea-Shell/aurea-shell/src/app/shutdown.rs` | Publishes shutdown request and joins compositor worker | Shell shutdown mechanics only |
| AURORA Runtime | `Aurea-Platform/aurea-runtime/src/runtime/` | Registers services, orders dependencies, starts services and rolls back/stops them | Generic service lifecycle; not desktop composition |
| Aurea Session | `Aurea-Platform/aurea-session/src/session.rs` | Owns libseat Seat and device registrations | Platform session and device authority |

## 3. Verified integration gaps

- `components/aurea-desktop/Cargo.toml` does not depend on `aurea-runtime`, `aurea-session` or `aurea-display`.
- `Aurea-Shell/aurea-shell/Cargo.toml` does not depend on `aurea-session` or `aurea-display`.
- The desktop entry point calls `app::run_with_keyboard_layout_manager`; it does not construct `AuroraRuntime` or call `AureaSession::open()`.
- `aurea-compositor` owns the Calloop loop and Wayland source adapter, but its manifest currently depends only on `calloop` and `aurea-wayland`; there is no DRM/Display event-source adapter in the compositor crate.
- `aurea-runtime` has no external dependencies and exposes a generic `ServiceLifecycle: Send + Sync` with synchronous `start()` and `stop()`.
- Runtime registration is closed once startup begins. Runtime startup follows declared dependencies; on a service start failure it stops the failing service and rolls back previously started services in reverse order.
- Shell's `ShellRuntime` and its `DesktopSession` are Shell lifecycle concepts. They are not the libseat-owning `AureaSession`.
- The compositor worker is created and joined by Shell. This worker lifecycle is not the AURORA service registry.

## 4. Important source/contract discrepancy

The current `AureaSession::open()` callback translates `SeatEvent::Disable` into a queued `SessionEvent::Pause`; it does not call `seat.disable()` inside the callback. `AureaSession::dispatch()` collects the queued transition, marks the session inactive and sets `disable_pending`; `acknowledge_disable()` is a separate operation that the future composition coordinator must call after collecting participant outcomes.

This is the deferred-acknowledgement primitive, not a production session coordinator. The owner-thread composition, participant inventory, bounded backend-specific failure policy and verified teardown outcomes are still missing. Keep the implementation and the target constraints in [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md) and [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md) distinct.

## 5. Modular document boundaries

The next lifecycle decisions must remain separate:

1. **Composition ownership:** which component constructs and owns each top-level resource.
2. **Startup sequence:** prerequisites and readiness boundaries, without embedding rollback details.
3. **Startup failure and rollback:** cleanup of only successfully acquired resources, with explicit ownership.
4. **Normal shutdown:** admission stop, service stop, participant quiescence and final resource release. See [Desktop Composition — Normal Shutdown](24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md).
5. **Session coordinator integration:** owner-thread dispatch and Disable/Enable transitions, consistent with documents 18 and 20. See [Session Coordinator — Desktop Integration Boundary](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md).

Each document must link to the others instead of copying their contracts. Do not create a universal lifecycle manager or speculative cross-service API.

## 6. Scope exclusions

This map does not define Rust traits, coordinator structs, channels, state enums, timeout values or new runtime APIs. It does not authorize code changes, builds, tests, CI, ISO generation or hardware validation.


## 7. DRM event-source composition blocker

Source review on 26 December 2026 confirms that `aurea-kms::create_event_source`
creates a Calloop `Generic<OwnedFd>` from a duplicate of the session-derived
DRM descriptor, and `aurea-kms::receive_kernel_events` decodes a complete
read batch before returning events. `aurea-display::DisplayDeviceRuntime`
owns the `KmsManager` and generation authority and now exposes
`dispatch_kms_event` as the validated Display-owned event entry point.

The missing link is not another event decoder or another event loop. It is the
composition-owned lifetime joining: (1) the DRM source registration token on
the compositor owner thread, (2) the Display runtime that receives decoded
events, and (3) the Session device registration that must remain alive until
the source is unregistered and its duplicate is dropped. Current desktop and
Shell manifests do not assemble these owners. The compositor crate has no
Display dependency or DRM source adapter. `DisplayDeviceRuntime::begin_close`
also has no registered-source ledger, so it cannot yet reject close while a
Calloop registration remains live.

Do not add a standalone compositor adapter or mark Display as a session
participant until the desktop composition root and its session coordinator
exist. The next implementation block is the composition-owned Session/Display
assembly and its explicit source-registration teardown contract; only then
can a DRM Calloop adapter be wired without inventing a second owner or leaving
an untracked duplicate descriptor.


## 8. Wayland runtime status — 26 December 2026

The compositor now exports `WaylandCompositorService`, which owns one `CompositorEventLoop<WaylandCoreState>`, the `WaylandServer`, persistent protocol state and the Wayland Calloop registration tokens. `run_until` dispatches that loop and explicitly unregisters the Wayland sources before returning. This establishes a concrete owner-thread runtime; it does not yet expose a composition-facing registration boundary for Session or Display sources.

The current Desktop factory still imports `aurea_compositor::service::WaylandCompositorFactory` and legacy wallpaper types, while the compositor service module exports only `WaylandCompositorService`. Shell still constructs the compositor through `CompositorFactory::create(CompositorCreateInfo)` and dispatches it through `CompositorService::run`. Therefore the new runtime is not yet the service used by the running Desktop path, and the legacy aggregate contract must be migrated deliberately rather than renamed or recreated.

The next implementation boundary is to reconcile the Desktop/Shell factory and worker contract with the concrete runtime, while keeping the event loop on the compositor worker. Only after the composition root can own the runtime and register owner-thread sources should it construct the single `AureaSession`, reuse `AureaSession::create_event_source()`, dispatch Session events, and coordinate participant outcomes. Do not add Session as a compositor dependency, a second event loop, or a second Seat owner.


## 9. Desktop factory/runtime seam re-audit — 27 December 2026

The source search finds no definition of `WaylandCompositorFactory`, `WallpaperAsset` or `WallpaperFitMode` in the current compositor crate; `service/mod.rs` exports only `WaylandCompositorService`. The Desktop factory therefore remains a stale adapter, not an implementation of the new runtime. The Shell API still requires the transitional `CompositorFactory` / `CompositorCreateInfo` path, while the concrete runtime offers `bind`, source registration and `run_until` but does not publish a ready socket through Shell's startup handshake.

The next seam must be explicit about readiness data, not merely a boolean: the owner-thread entry constructs the runtime, obtains its actual bound socket name, publishes that identity to Shell, then waits for Shell's start gate and dispatches. This contract must not transfer the runtime, Calloop handle, Session Seat or Display resources across threads. The stale wallpaper builder calls must be migrated to their actual owner rather than restored in the compositor as compatibility shims.
