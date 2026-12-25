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

- `components/aurea-desktop/Cargo.toml` does not depend on `aurea-runtime` or `aurea-session`.
- The desktop entry point calls `app::run_with_keyboard_layout_manager`; it does not construct `AuroraRuntime` or call `AureaSession::open()`.
- `aurea-runtime` has no external dependencies and exposes a generic `ServiceLifecycle: Send + Sync` with synchronous `start()` and `stop()`.
- Runtime registration is closed once startup begins. Runtime startup follows declared dependencies; on a service start failure it stops the failing service and rolls back previously started services in reverse order.
- Shell's `ShellRuntime` and its `DesktopSession` are Shell lifecycle concepts. They are not the libseat-owning `AureaSession`.
- The compositor worker is created and joined by Shell. This worker lifecycle is not the AURORA service registry.

## 4. Important source/contract discrepancy

The current `AureaSession::open()` callback acknowledges `SeatEvent::Disable` by calling `seat.disable()` inside the callback, then queues `SessionEvent::Pause`. This does not implement the quiescence-before-acknowledgement sequence specified by [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md) and [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md).

The architecture contract is a target constraint, not evidence that the current session implementation already satisfies it. This discrepancy must be resolved before claiming a production session coordinator.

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
