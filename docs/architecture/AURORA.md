# AURORA — AureaOS Service Architecture

**AURORA** means **AureaOS Unified Runtime & Orchestration Architecture**.

AURORA is the architectural identity of AureaOS-owned platform services and
their public contracts. It is not a single daemon, framework, compatibility
layer, or replacement compositor. Each service remains independently
implemented, testable, versionable, and replaceable behind an explicit API.

## Public contract and implementation

AURORA separates three responsibilities:

1. **API contracts** — technology-independent types, traits, commands, events,
   and documented semantics. These live in `aurea-desktop-api`.
2. **Native services** — AureaOS-owned policy and state machines. These live
   in focused service crates such as `aurea-input`.
3. **Platform adapters** — Linux hardware access and protocol translation.
   These live in backend crates such as `aurea-input-linux` and in narrowly
   scoped compositor adapters.

A consumer should depend on the public contract and service interface, not
reach into another component's private implementation. Adapters translate
external concepts at the boundary; they must not leak backend or protocol
types into AURORA-owned domain state.

## Service naming

The family name is **AURORA**. Individual services retain descriptive,
stable names under that family, for example:

- **AURORA Input** — device identity, lifecycle, keyboard, pointer, touch,
  tablet and input policy.
- **AURORA Display** — output identity, geometry, transforms and display policy.
- **AURORA Clipboard** — system clipboard ownership and transfer semantics.
- **AURORA Notifications** — notification lifecycle and presentation contracts.

The AURORA name identifies architectural ownership; it does not require every
service to become a separate process or crate. Boundaries are defined by
responsibility and public contracts, not by branding alone.

## Rules

- Public contracts are defined before consumers are adapted to them.
- No protocol slot, backend handle, file descriptor, or third-party type is
  an AureaOS domain identity.
- Service implementations own policy and lifecycle; adapters own translation.
- No service may depend on the compositor merely to become usable.
- Public API changes must update documentation and contract-level tests.
- Keep modules focused and cohesive; avoid catch-all managers and facade APIs
  that hide unrelated responsibilities.
- Do not duplicate a third-party framework's full architecture. Own only the
  services, policies, and contracts that are genuinely AureaOS responsibilities.

## Input contact contract

The direct-touch public contract is
`aurea_desktop_api::input::touchscreen`. The implementation is
`aurea_input::TouchContactManager`, which implements
`TouchContactService`. Wayland seat slots remain compositor-adapter details
and are not part of the public contact identity.

This is the reference pattern for future service extraction: publish the
contract in the API crate, implement it in the owning service crate, and keep
protocol/backend adaptation at the edge.
