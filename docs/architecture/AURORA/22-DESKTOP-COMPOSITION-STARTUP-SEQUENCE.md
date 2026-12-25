<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Composition — Startup Sequence

**Status:** source-backed current sequence plus architectural constraints for future composition. No implementation API is defined here.

## 1. Scope

This document covers startup ordering and readiness boundaries only. Startup failure cleanup belongs to [Startup Failure and Rollback](22-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md) once that separate document exists; normal shutdown is a separate decision. This document does not authorize implementation.

## 2. Current startup sequence in source

### 2.1 Process preparation — desktop entry point

`components/aurea-desktop/src/main.rs` currently:

1. Initializes persistent diagnostics where possible.
2. Loads locale, keyboard-layout and wallpaper/workspace preferences, using documented fallback behavior when optional preferences are unavailable.
3. Creates the optional keyboard-layout service from the configured XKB rules path.
4. Builds the desktop compositor factory and supplies persisted workspace and wallpaper state.
5. Invokes the Shell application entry point.

These are desktop preparation steps. They do not open Aurea Session or start AURORA Runtime.

### 2.2 Shell preparation — before compositor thread creation

`Aurea-Shell/aurea-shell/src/app.rs` creates Shell controllers, channels, ShellRuntime and the compositor creation information. It attaches Shell-owned integrations and prepares the shutdown signal and readiness/capability handoff channels.

This preparation establishes the objects passed between Shell and the compositor. It does not mean the compositor is already dispatching Wayland requests.

### 2.3 Compositor construction and readiness

The Shell starts `compositor_worker::run` on a dedicated thread. On that thread:

1. The factory creates the compositor service.
2. The worker takes the private input-method capability.
3. The worker transfers that capability to Shell.
4. The worker reports readiness.
5. The worker waits for the explicit start signal before entering compositor dispatch.

The current readiness handshake therefore means compositor construction and capability transfer succeeded. It does not mean the compositor event loop is already dispatching.

If the worker exits before reporting readiness, `readiness::await_compositor_ready` joins it and returns an error rather than detaching the thread.

### 2.4 Shell runtime and dispatch gate

After compositor readiness and capability handoff, Shell starts its own `ShellRuntime`. It then registers the shutdown handler and sends the start signal to the compositor worker.

Only after the worker begins compositor dispatch does Shell create the private input-method client, whose initial Wayland registry roundtrip requires a dispatching server. Shell then enters its event loop.

This order is an observed property of the current Shell implementation. It must not be generalized into a claim that AURORA Runtime or Aurea Session is already part of desktop startup.

## 3. Future composition constraints

When the native desktop composition is reconstructed around AURORA and Aurea Session, preserve these boundaries:

1. **Construct owner-thread infrastructure first.** The event loop and the owner context for non-`Send` platform resources must be established on the thread that will operate them.
2. **Acquire the authoritative session before session-bound devices.** A single Aurea Session instance must be owned by the composition coordinator. Device consumers must use that same instance; no consumer may open seat-managed nodes before the session grants access.
3. **Register session event dispatch before dependent consumers can wait on it.** Any service operation that requires owner-thread work must not block startup before the owner loop can dispatch and process that work.
4. **Construct consumers before declaring them ready.** A consumer that needs a session device is not ready merely because its Rust object exists. Its own resource acquisition and initialization must succeed.
5. **Register pause participation only after teardown exists.** A consumer must not be advertised as a session participant until it can stop I/O, release duplicated descriptors and close its session registration according to documents 18 and 20.
6. **Start generic AURORA services in dependency order.** Runtime registration and dependency validation happen before `AuroraRuntime::start_all()`. Runtime readiness applies to registered services only; it is not proof that unrelated owner-thread resources or Shell presentation are ready.
7. **Start presentation after its required dependencies are ready.** Shell must not expose controls for services that have not reached their own readiness condition.
8. **Publish desktop readiness last.** Desktop readiness is a composition-level result, not a synonym for compositor construction, session acquisition or Runtime startup individually.

## 4. Readiness is layered

Keep these concepts distinct:

- **Constructed:** the object exists; no operational guarantee follows.
- **Resource-ready:** the component acquired and verified the resources it owns.
- **Dispatch-ready:** the owning event loop is actively dispatching the events required by that component.
- **Service-ready:** the service completed its own startup contract.
- **Desktop-ready:** all required composition dependencies are ready and the presentation layer can safely operate.

Optional services may remain unavailable without blocking desktop readiness only when their optional status and degraded behavior are explicitly declared. Required dependencies must block the readiness of their dependents.

## 5. Decisions deliberately left open

This sequence does not choose:

- the future production composition-root module or its Rust type names;
- the exact event-loop topology or whether all services share one loop;
- a cross-thread command channel before a concrete consumer requires one;
- the final required/optional service inventory;
- the integration point between Shell and AURORA Runtime;
- startup rollback mechanics or normal shutdown ordering.

Those decisions belong to their own focused contracts. In particular, do not insert `AureaSession` into `ServiceLifecycle: Send + Sync`, and do not treat Shell's `DesktopSession` as the libseat session.

## 6. Source status and blocker

The current desktop manifest does not depend on `aurea-runtime` or `aurea-session`; the current desktop entry point does not construct either. The sequence above therefore distinguishes observed Shell startup from future AURORA composition requirements.

The current `AureaSession::open()` Disable callback still acknowledges inside the callback before consumer quiescence. Documents 18 and 20 define the required target behavior; this source discrepancy remains a blocker to claiming session-aware production startup.

No code, API, test, build, CI, ISO or hardware change is authorized by this document.

## 7. Related contracts

- [Desktop Composition — Current Ownership Map](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Session Pause — Participant Inventory](19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
