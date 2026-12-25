<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Desktop Composition — Device Lighting Integration Blocker

**Status:** source-backed review of current `main`. This document records
composition gaps that block safe Device Lighting integration. It is not an
implementation proposal for wiring every service and does not authorize
desktop reconnection work. No build, test, CI, ISO or hardware validation
was performed or authorized.

## 1. Files reviewed

- `components/aurea-desktop/Cargo.toml`;
- `components/aurea-desktop/src/main.rs`;
- `components/aurea-desktop/src/compositor_factory.rs`;
- `Aurea-Shell/aurea-shell/Cargo.toml`;
- `Aurea-Shell/aurea-shell/src/app.rs`;
- `Aurea-Platform/aurea-runtime/Cargo.toml` and runtime source;
- `Aurea-Platform/aurea-session/Cargo.toml` and public/session source;
- `Aurea-Platform/aurea-input-linux/Cargo.toml`, backend and session adapter.

This is source inspection only. No runtime execution or tests were performed.

## 2. Current desktop composition

The current desktop executable is `components/aurea-desktop/src/main.rs`.
It constructs the Shell configuration, loads persisted preferences, creates
the keyboard layout service through `aurea-input-linux`, builds a
`DesktopCompositorFactory` and calls
`aurea_shell::app::run_with_keyboard_layout_manager`.

The Shell constructs its own `ShellRuntime`, controllers, channels and
platform service attachments. It starts the compositor worker and coordinates
Shell shutdown.

This is the current composition path. It is not yet the AURORA
`AuroraRuntime` service composition.

## 3. Verified integration gaps

### AURORA runtime

- `components/aurea-desktop/Cargo.toml` does not depend on
  `aurea-runtime`.
- `Aurea-Shell/aurea-shell/Cargo.toml` does not depend on
  `aurea-runtime`.
- Repository search finds `AuroraRuntime` used in its own implementation,
  tests and architecture documentation, but not in the production desktop
  entry point or Shell.
- No production `ServiceRegistration` composition is currently established.

Therefore, the runtime's registration/start/stop foundation exists, but the
desktop does not yet compose its services through it.

### Aurea Session

- `components/aurea-desktop/Cargo.toml` does not directly depend on
  `aurea-session`.
- `Aurea-Shell/aurea-shell/Cargo.toml` does not directly depend on
  `aurea-session`.
- `aurea-input-linux` depends on `aurea-session` and defines
  `AureaSessionInputAccess`, which adapts an already-created
  `Rc<RefCell<AureaSession>>` into libinput device access.
- The reviewed production desktop `main.rs` creates the keyboard layout
  service but does not open `AureaSession` or construct
  `LinuxInputBackend`.
- Repository search finds no production call to `AureaSession::open()`.

Thus the session service and its Input adapter exist, but the reviewed
production composition does not yet establish the authoritative session
instance or its event-dispatch owner.

### Shell event bus

The Shell has an `EventBus`, but it is a Shell-local coordination mechanism.
It is not the AURORA service event contract, does not own the system seat and
must not be reused as a global hardware/session event bus merely because it
already exists.

## 4. Consequence for Device Lighting

Device Lighting cannot safely be registered or wired into the production
desktop yet. Its lifecycle needs a clear owner for:

- the authoritative Aurea Session instance;
- session event dispatch and ordered pause/resume transitions;
- provider resource close/reacquisition ordering;
- AURORA service construction and registration;
- service readiness and reverse-order shutdown.

Guessing these owners now would create a second session authority, bypass
AURORA composition, or introduce a private callback/event path that will need
to be rewritten.

## 5. Decision

Do not add `aurea-runtime` or `aurea-session` dependencies directly to
Device Lighting's public API or to the Shell merely to make the new service
appear integrated.

Do not create a second `AureaSession` instance inside Device Lighting.
Do not instantiate session-owned device access from Settings, Shell UI or
the compositor.
Do not add a generic runtime pause/resume API or global event bus to bypass
the missing composition owner.

The next architecture block is the AURORA desktop composition boundary:
identify one authoritative owner for session creation/dispatch, runtime
registration, service dependency injection and shutdown. This is a broader
platform foundation and must be completed before integrating Device Lighting
or other session-dependent providers.

## 6. Required sequence

1. Map the current Shell/compositor worker lifecycle and shutdown handoff.
2. Define the AURORA composition owner without making Shell a domain-service
   owner.
3. Decide whether Aurea Session is a runtime-registered service or a
   composition-owned platform resource, with one authoritative instance.
4. Define ordered session transition delivery and pause acknowledgement for
   dependent services without a global event bus.
5. Define how the composition owner constructs and registers domain services
   with `AuroraRuntime`.
6. Define startup failure, rollback and shutdown ordering for the actual
   desktop services.
7. Only after that foundation is approved, return to Device Lighting and
   implement its service lifecycle.

Do not reconnect all existing services in one change. Complete the
composition contract first, then migrate one service at a time.

## 7. Relationship to Device Lighting documents

- [Endpoint identity and lifecycle](14-DEVICE-LIGHTING-ENDPOINT-LIFECYCLE.md)
- [Linux provider boundary](13-DEVICE-LIGHTING-LINUX-PROVIDER-BOUNDARY.md)
- [Runtime composition requirements](15-DEVICE-LIGHTING-RUNTIME-COMPOSITION.md)
- [AURORA contracts and events](03-CONTRACTS-AND-EVENTS.md)

No build, test, CI, ISO or hardware campaign is authorized by this document.


## Correction after compositor-removal source review

The desktop entry point still contains references to the former compositor API,
but the current `Aurea-Platform/aurea-compositor` crate contains only its
reconstruction boundary and has no compositor implementation or dependencies.
Accordingly, the entry point described above is retained composition source,
not evidence of a currently buildable or operational production desktop.

The current Shell also owns a separate `ShellRuntime` and
`DesktopSession`; these are Shell lifecycle/presentation constructs and
must not be confused with AURORA service composition or the authoritative
libseat `AureaSession`.

The authoritative composition and session ownership decision is now recorded
in [AURORA Desktop Composition — Session Ownership](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md).
