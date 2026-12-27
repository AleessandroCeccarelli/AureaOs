<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Composition — Startup Sequence

**Status:** source-backed current sequence, implemented transport-factory boundary, and architectural constraints for future composition.

## 1. Scope

This document records startup ordering, readiness boundaries, and the current implementation status. It does not define additional implementation APIs; new contracts must be specified in their owning architecture documents before implementation. Startup failure cleanup belongs to [Startup Failure and Rollback](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md) once that separate document exists; normal shutdown is a separate decision.

## 2. Current startup sequence in source

### 2.1 Process preparation — desktop entry point

`components/aurea-desktop/src/main.rs` currently:

1. Initializes persistent diagnostics where possible.
2. Loads locale, keyboard-layout and wallpaper/workspace preferences, using documented fallback behavior when optional preferences are unavailable.
3. Creates the optional keyboard-layout service from the configured XKB rules path.
4. Builds the transitional desktop compositor factory and supplies persisted workspace and wallpaper state. The native `WaylandCompositorFactory` exists and is used by this adapter, but the adapter still calls configuration methods and wallpaper types that have not yet been implemented in `aurea-compositor`; this remains a source-level integration gap.
5. Invokes the Shell application entry point.

These are desktop preparation steps. They do not open Aurea Session or start AURORA Runtime.

### 2.2 Shell preparation — before compositor thread creation

`Aurea-Shell/aurea-shell/src/app.rs` creates Shell controllers, channels, ShellRuntime and the compositor creation information. It attaches Shell-owned integrations and prepares the shutdown signal and readiness/capability handoff channels.

This preparation establishes the objects passed between Shell and the compositor. It does not mean the compositor is already dispatching Wayland requests.

### 2.3 Compositor construction and readiness

The Shell starts `compositor_worker::run` on a dedicated thread. On that thread, the worker closure invokes `CompositorFactory::create`; the desktop adapter delegates to `WaylandCompositorFactory`, which binds and constructs `WaylandCompositorService`. The service exposes its bound display identity as an owned string; the worker publishes that value through a typed readiness channel, waits for the explicit start signal and invokes `CompositorService::run`, which dispatches the native Wayland runtime. The legacy `CompositorCreateInfo` dependencies are retained by the transitional native service but are not yet consumed by their native domain owners. The private input-method-v2 client and one-shot capability handoff have been retired.

The current readiness handshake means that the factory returned successfully, the native Wayland runtime was constructed with its event sources registered, and its non-empty display identity was published to Shell. It does not mean the compositor event loop is already dispatching; dispatch begins only after Shell releases the start gate. Shell retains the identity and supplies `WAYLAND_DISPLAY` through the environment of each `gtk-launch` child process; it does not mutate process-global environment state.

If the worker exits before reporting readiness, `readiness::await_compositor_ready` joins it and returns an error rather than detaching the thread.

### 2.4 Shell runtime and dispatch gate

After the current compositor readiness signal, Shell starts its own `ShellRuntime`. It then registers the shutdown handler and sends the start signal to the compositor worker. Shell then enters its event loop. There is no longer a private input-method client creation step.

This order is an observed property of the current transitional Shell implementation. It must not be generalized into a claim that the concrete native Wayland runtime, AURORA Runtime or Aurea Session is already part of desktop startup.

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

## 6. Source status and blockers

The current desktop manifest does not depend on `aurea-runtime` or `aurea-session`; the current desktop entry point does not construct either. The sequence above therefore distinguishes observed Shell startup from future AURORA composition requirements.

The compositor contains a modular `service/native_factory/` boundary: `socket_binding.rs` owns validated bounded socket policy, `manager.rs` constructs the owner-thread runtime, and `mod.rs` exports the factory and policy. `WaylandCompositorFactory` implements the shared `CompositorFactory` contract and the resulting service delegates dispatch/shutdown to `WaylandCompositorService`. The compositor crate declares its `aurea-desktop-api` dependency. The transitional service retains the incoming `CompositorCreateInfo` as owned dependencies so receivers/providers are not silently dropped; it does not claim to consume those desktop/input/text/clipboard domains. This is an implemented native transport factory seam, not full desktop feature integration. However, `components/aurea-desktop/src/compositor_factory.rs` still calls factory builder methods for keyboard layout, workspace registry, wallpaper preferences, workspace wallpapers and Trash state, and imports `WallpaperAsset` / `WallpaperFitMode`; these APIs and types are not yet present in the compositor crate. The Shell startup path still constructs the legacy `CompositorCreateInfo` bundle, but readiness now carries the bound display identity to Shell and the Shell's catalog-validated `gtk-launch` paths pass it to child processes.

The `AureaSession::open()` Disable callback still acknowledges inside the callback before consumer quiescence. Documents 18 and 20 define the required target behavior; this source discrepancy remains a blocker to claiming session-aware production startup.

This document records source-backed behavior and constraints only. No build, test, CI, ISO or hardware validation is claimed.

## 7. Related contracts

- [Desktop Composition — Current Ownership Map](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Session Pause — Participant Inventory](19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)


## 8. Desktop runtime handoff checkpoint — 27 December 2026

The typed readiness handoff is implemented. `CompositorService::display_name()` returns an owned identity; the native factory captures the bound socket name and rejects a runtime that cannot provide it. Shell's readiness channel carries `String`, validates non-empty identity before publication, and stores it in `ShellRuntime`. The service, Calloop handle, source registry capability and all non-`Send` runtime state remain on the worker thread.

The compositor runtime now exposes `bind_auto(basename, suffixes)` and delegates to `WaylandServer::bind_auto`. The caller must provide an explicit suffix range; ranges larger than 32 candidates or with reversed bounds are rejected before probing. This is a bounded allocation primitive, not yet the Desktop production policy: Desktop still needs to choose and document its basename, suffix range, collision behavior and fallback policy. A fixed guessed name is not an acceptable production policy. The Shell now applies the published identity to each `gtk-launch` child through `Command::env("WAYLAND_DISPLAY", ...)`, covering Fides, Quick Launch and catalog-validated application launch. This is scoped to the child process and inherited by the launched application; direct application launchers and other process creation paths must use the same session-owned display context when they are integrated.

The public Shell boundary must accept a Desktop-owned worker entry without exposing internal worker synchronization types or reviving `CompositorCreateInfo`. Keep the old adapter isolated until the new path owns each still-required domain interaction. Do not silently drop input, text insertion, clipboard or desktop policy receivers as a shortcut.
