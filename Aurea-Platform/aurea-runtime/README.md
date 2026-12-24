<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Runtime

This crate contains the technology-neutral service composition and lifecycle
foundation for AURORA. Its source is split by responsibility rather than
concentrated in a single implementation file.

## Source layout

```text
src/
├── lib.rs
├── error.rs
├── service/
│   ├── mod.rs
│   ├── id.rs
│   ├── state.rs
│   ├── lifecycle.rs
│   └── registration.rs
└── runtime/
    ├── mod.rs
    ├── dependencies.rs
    ├── startup.rs
    └── shutdown.rs
```

- `service/id.rs`: stable service identity and validation.
- `service/state.rs`: observable lifecycle states.
- `service/lifecycle.rs`: minimal start/stop contract.
- `service/registration.rs`: registration metadata and dependency declarations.
- `runtime/dependencies.rs`: required/optional dependency validation, cycle detection and deterministic topological ordering.
- `runtime/mod.rs`: service registry and public lifecycle facade.
- `runtime/startup.rs`: ordered startup and reverse rollback.
- `runtime/shutdown.rs`: best-effort reverse-order shutdown.
- `error.rs`: typed composition and lifecycle errors.
- `lib.rs`: public crate facade only.

## Responsibilities

- Register services under stable IDs.
- Declare required and optional dependencies.
- Validate missing required dependencies and dependency cycles.
- Calculate deterministic startup order.
- Start services in dependency order.
- Roll back partially completed startup in reverse order.
- Publish lifecycle states to the composition owner.
- Stop ready services in reverse dependency order and attempt all cleanup.

## Deliberate limits

This crate is a lifecycle foundation, not yet the complete production
supervisor. It does not create operating-system processes, load plugins,
discover hardware, provide a global event bus, implement health polling,
restart failed services, or persist service state.

A failed startup or completed shutdown seals the current runtime instance.
Restart policy is intentionally absent until services declare restart safety
and resource reacquisition semantics.

## Boundaries

The crate has no dependency on the compositor, Wayland, a graphics backend,
libinput, udev or Fedora-specific APIs. Services are supplied through the
small `ServiceLifecycle` contract. Domain state and policy remain inside the
owning service.

## Tests

Unit tests cover dependency ordering, missing dependencies, cycles, optional
dependencies, duplicate registration, partial-start cleanup, reverse shutdown,
one-shot lifecycle behavior and empty-runtime readiness. They are maintained
with the implementation; this document does not claim that they have been
executed.
