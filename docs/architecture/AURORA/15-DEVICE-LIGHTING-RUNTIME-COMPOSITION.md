<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Device Lighting — Runtime Composition Boundary

**Status:** source-backed composition review and architecture decision. This
document records the current AURORA runtime capabilities and the safe
integration boundary for Device Lighting. It does not implement service
registration or session event routing. No build, test, CI, ISO or hardware
validation was performed or authorized.

## 1. Current runtime source

Reviewed current `main` source:

- `Aurea-Platform/aurea-runtime/Cargo.toml`;
- `src/service/lifecycle.rs`;
- `src/service/registration.rs`;
- `src/service/state.rs`;
- `src/runtime/mod.rs`;
- `src/runtime/dependencies.rs`;
- `src/runtime/startup.rs`;
- `src/runtime/shutdown.rs`;
- `README.md`.

The crate is intentionally technology-neutral and has no platform or domain
dependencies. It provides:

- stable service IDs and registration metadata;
- required/optional dependency declarations;
- dependency validation and deterministic startup order;
- one-shot service startup and reverse-order rollback;
- reverse dependency-order shutdown;
- observable Registered, Starting, Ready, Stopping, Stopped and Failed states.

The current `ServiceLifecycle` contract contains only synchronous
`start()` and `stop()` operations. The runtime does not currently provide:

- dynamic registration after startup;
- service restart or recovery policy;
- provider discovery or hotplug;
- provider-level registration or removal;
- service pause/resume callbacks;
- session event distribution;
- health polling or a global event bus.

A failed startup or completed shutdown seals the runtime instance. This is
intentional and must not be bypassed by adding ad hoc restart behavior to
Device Lighting.

## 2. Integration decision

Device Lighting is one AURORA service from the runtime's perspective. Its
Linux adapter and verified providers are private implementation dependencies
owned by the Device Lighting service.

The composition owner constructs the service and its provider set before
runtime startup, then registers one service lifecycle object. The runtime
starts and stops that service according to its declared service dependencies.

The runtime must not register each LED/HID provider as a separate AURORA
service. A provider is an internal implementation unit, not an independently
owned domain service.

The Device Lighting service owns:

- provider inventory and provider lifecycle;
- endpoint registry, identity and generations;
- discovery reconciliation and hotplug processing;
- capability verification;
- command validation and dispatch;
- endpoint unavailable/removal semantics;
- provider resource cleanup.

AURORA runtime owns only the outer service lifecycle and dependency ordering.

## 3. Dependency declarations

Do not declare speculative dependencies.

- Device Lighting has no dependency on Input or the Input Linux adapter.
- Device Lighting does not depend on the compositor, Shell, Settings or
  Display UI.
- A dependency on Aurea Session is justified only for providers that require
  session-managed device-node access and only if Aurea Session is represented
  as a registered runtime service in the actual composition.
- A sysfs-only provider does not gain a dependency on Aurea Session merely
  because it controls a peripheral.
- If the service can operate with no supported devices, absence of an
  optional provider or endpoint must not prevent service readiness.
- A provider initialization failure must be classified according to whether
  that provider is required for the declared product configuration. It must
  not be silently treated as a supported device or cause unrelated providers
  to disappear.

The current repository review does not establish a production composition
that registers Aurea Session and Device Lighting together. Therefore the
exact `ServiceId` dependency list is not approved by this document.

## 4. Session pause/resume boundary — unresolved composition gap

Aurea Session owns seat activation and device-node registrations. Its current
API exposes dispatch of session events to its caller. The runtime does not
subscribe to or distribute these events.

The Device Lighting lifecycle specification requires access-dependent
providers to stop I/O and invalidate endpoint generations on session pause,
then reacquire and revalidate on resume. This must be connected without
making the runtime a hardware manager or introducing a global event bus.

Before implementation, the composition owner must identify:

1. Which component owns the authoritative Aurea Session instance and calls
   its event dispatch.
2. How session transitions are delivered to each service that genuinely
   depends on them.
3. How delivery is ordered against provider I/O and descriptor close.
4. How each service acknowledges completion of pause before the session
   owner closes/revokes access.
5. How resume reactivation is ordered after session access becomes available.
6. How services without session-bound providers avoid an unnecessary
   dependency.

The current `ServiceLifecycle` trait cannot express these transitions.
Do not add `pause()`/`resume()` to the generic runtime contract until the
same semantics are required by multiple services and the session coordinator
ownership is established.

The next design should prefer a narrow session lifecycle notification or
explicit service-specific coordination at the composition boundary. The
notification must be bounded and ordered. It must not expose libseat types,
raw descriptors or platform implementation details through a public domain
API. No generic event bus is approved.

This is an explicit integration blocker, not permission to improvise a
callback path inside the Device Lighting provider.

## 5. Startup and shutdown ordering

At startup:

1. The composition owner constructs the service and its provider instances.
2. Required dependencies are registered and validated by AURORA runtime.
3. Runtime invokes Device Lighting `start()` in dependency order.
4. Device Lighting initializes provider resources and discovery observation.
5. Candidate devices are verified and the service publishes its initial
   authoritative snapshot.
6. The service reports startup success only when its required internal
   resources are ready. Zero supported peripherals is a valid ready state.

At shutdown:

1. Runtime invokes Device Lighting `stop()` in reverse dependency order.
2. Device Lighting rejects new commands and invalidates endpoint references.
3. It stops discovery observation and drains/cancels bounded provider I/O.
4. It releases provider resources and session registrations in the correct
   ownership order.
5. It returns only after its owned resources are released.

If a provider cannot be safely stopped, the service returns a failure with
private diagnostics. The runtime's existing best-effort shutdown continues
stopping other services. Do not retain descriptors or silently claim a clean
shutdown.

## 6. Provider failure and recovery

The runtime does not restart failed services. Device Lighting must not add
unbounded retry loops or silently recreate providers outside an approved
lifecycle.

A provider that temporarily loses access may mark its endpoints Unavailable
and reconcile them when its own observation mechanism reports recovery, as
long as the service itself remains operational and resource ownership is
clear.

If the Device Lighting service itself fails, its runtime state is Failed.
Recovery requires a separately approved service restart/recomposition policy;
the current runtime instance cannot be reused after a failed startup or
completed shutdown.

## 7. Implementation boundary

The current safe integration target is:

```text
AURORA composition owner
        |
        +---- Aurea Session (authoritative seat owner)
        |
        +---- AuroraRuntime
                 |
                 +---- Device Lighting ServiceLifecycle
                           |
                           +---- endpoint registry
                           +---- Linux discovery adapter
                           +---- LED provider (when verified)
                           +---- platform backlight provider (when verified)
                           +---- protocol-specific HID provider (when approved)
```

This is a conceptual ownership map, not a current source call graph. The
composition owner and session event routing remain to be identified from the
current desktop entry point before any integration code is written.

## 8. Required next decisions

1. Trace the current desktop composition entry point and identify the actual
   owner of `AuroraRuntime` and `AureaSession`.
2. Determine whether Aurea Session is registered in the runtime or remains a
   composition-owned platform resource.
3. Define ordered session pause/resume delivery and acknowledgement for
   session-dependent services.
4. Confirm Device Lighting's required/optional runtime dependencies from the
   actual provider set.
5. Only after these decisions, design the Device Lighting service constructor
   and its `ServiceLifecycle` implementation.

Do not change the generic runtime lifecycle contract just for Device Lighting.
Do not create a provider registry in `aurea-runtime`. Do not add a global
event bus, restart supervisor or speculative service dependency.

No build, test, CI, ISO or hardware campaign is authorized by this document.
