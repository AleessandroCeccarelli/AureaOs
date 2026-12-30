<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Calloop Boundary Audit — 30 December 2026

## 1. Purpose and scope

This focused pass examines the direct `calloop = 0.14.5` dependencies across the current AureaOS workspace and the source-level role visible in the compositor, Wayland, Session, KMS, Input and Desktop composition layers.

It follows:
- [AUREAOS-DEPENDENCY-AUDIT-2026-12-30.md](./AUREAOS-DEPENDENCY-AUDIT-2026-12-30.md)
- [AUREAOS-DEPENDENCY-CALLSITE-AUDIT-2026-12-30.md](./AUREAOS-DEPENDENCY-CALLSITE-AUDIT-2026-12-30.md)

This is not a benchmark, runtime or native-linkage assessment. No build, test, CI, ISO or hardware validation was performed.

## 2. Direct dependency locations

The current manifests declare the same pinned Calloop release in these six packages:

| Package | Manifest | Source-level role |
|---|---|---|
| `aurea-session` | `Aurea-Platform/aurea-session/Cargo.toml` | Exposes the seat backend FD as a generic readiness source. |
| `aurea-kms` | `Aurea-Platform/aurea-kms/Cargo.toml` | KMS event readiness integration; see the KMS event-source modules. |
| `aurea-input-linux` | `Aurea-Platform/aurea-input-linux/Cargo.toml` | Implements a native Calloop EventSource around the libinput context. |
| `aurea-wayland` | `Aurea-Platform/aurea-wayland/Cargo.toml` | Wayland protocol/server service package; its manifest-level direct dependency is distinct from the compositor's concrete event registration. |
| `aurea-compositor` | `Aurea-Platform/aurea-compositor/Cargo.toml` | Owns the single compositor EventLoop and source registration/teardown boundary. |
| `aurea-desktop` | `components/aurea-desktop/Cargo.toml` | Uses Calloop callback return types at the composition-owned Session registration boundary. |

The `aurea-runtime` crate currently has no direct Calloop dependency. Its technology-neutral lifecycle API should not be coupled to a particular event-loop implementation without a separately documented need.

## 3. Concrete integration findings

### 3.1 Compositor owns one event loop

Source: `Aurea-Platform/aurea-compositor/src/event_loop.rs`.

`CompositorEventLoop<T>` owns one `calloop::EventLoop`, creates it on the compositor owner thread, exposes a `LoopHandle` for source registration and dispatches it with a caller-provided timeout and state.

The module explicitly states that platform domains register their own sources and that the loop does not take ownership of their policies or resources.

Decision: this is a well-defined integration boundary. Calloop currently provides event multiplexing, not compositor architecture or domain policy.

### 3.2 Wayland descriptors are registered on that same loop

Source: `Aurea-Platform/aurea-compositor/src/wayland.rs`.

`WaylandEventSources` registers two `Generic` FD sources (listener and display) using READ/level-triggered readiness. Callbacks accept clients, dispatch clients and flush output. The source owner explicitly unregisters both registrations before the server or event loop is dropped.

The source duplicates the server descriptors, so Calloop registrations do not take ownership of the server's own descriptors.

Decision: retain the event integration boundary. A replacement must preserve explicit registration tokens, callback error propagation and source removal ordering.

### 3.3 Domain source registry hides Calloop tokens

Source: `Aurea-Platform/aurea-compositor/src/service/source_registry/registry.rs`.

`CompositorSourceControl` exposes narrow register/unregister/count operations. It keeps the underlying `LoopHandle` and `RegistrationToken` private, tracks registrations, rejects registration after close and removes all remaining sources during registry shutdown.

Decision: preserve this AureaOS-owned capability boundary regardless of the eventual event backend. It prevents Calloop tokens from becoming cross-domain public contracts.

### 3.4 Session source

Source: `Aurea-Platform/aurea-session/src/session/backend/libseat.rs`.

The private libseat adapter duplicates the seat event FD and wraps it in a generic READ/level-triggered source. Session exposes the source to the composition owner; the backend-specific seat handle remains private.

Decision: Calloop is only the readiness adapter here. The architectural replacement case remains libseat's incomplete Session lifecycle boundary, not Calloop itself.

### 3.5 Input source

Source: `Aurea-Platform/aurea-input-linux/src/backend.rs`.

`LinuxInputBackend` implements `calloop::EventSource` around the libinput context FD. It registers, re-registers and unregisters the FD; on readiness it dispatches libinput and sends normalized ingress envelopes to the callback. Shutdown refuses to proceed while the event source remains registered.

Decision: Calloop is deeply integrated with the libinput event source contract. Any replacement must preserve owner-thread dispatch, readiness semantics, source registration identity and the required unregister-before-destroy lifecycle.

### 3.6 Desktop composition

Source: `components/aurea-desktop/src/composition/session/owner.rs`.

The composition root registers the Session source through the compositor's narrow source-control API. The callback uses `calloop::PostAction::Continue`, queues transitions, and leaves consumption to the post-dispatch composition hook.

Decision: Desktop should ideally depend on AureaOS compositor/service contracts rather than Calloop callback types directly. The direct dependency appears to be used for a callback return type in this integration. A later API cleanup could move the callback type behind `aurea-compositor` without changing the underlying event loop. This is a boundary tightening, not a reason to replace Calloop.

## 4. Decision

**Calloop: KEEP for now; REVIEW as a shared foundational dependency. Do not remove it in this pass.**

Reasons:
- Six core packages declare it directly.
- The compositor uses it as the single owner-thread event loop for Wayland and domain sources.
- Input integrates its native libinput FD through the EventSource trait.
- Session exposes readiness sources through the same loop.
- KMS event integration is also designed around the same readiness architecture.
- Explicit registration and teardown are already important to device safety and resource retirement.

An AureaOS event-runtime abstraction may be worth considering, but only if it provides a stable boundary and real lifecycle/observability/fairness benefits. It must not become a second poller or event loop running beside Calloop.

## 5. Safe boundary improvements before replacement

1. Keep all Calloop types private to platform/compositor integration crates where possible.
2. Remove direct Calloop type exposure from `aurea-desktop` by giving the compositor a small callback-registration contract (or a compositor-owned callback result type), if that can be done without weakening error propagation.
3. Keep the technology-neutral `aurea-runtime` free of Calloop.
4. Document source ownership and teardown order: unregister source, stop dispatch, quiesce consumers, release device registrations, then release underlying descriptors/resources.
5. Audit the KMS source implementation and every remaining workspace reference before estimating replacement scope.
6. Only then compare Calloop with a potential AureaOS-owned event-runtime façade. Do not design a custom reactor merely to remove a dependency name.

## 6. Open questions / limits

- This pass does not establish a complete source-level inventory of every Calloop symbol in all 1,000+ Rust source files.
- KMS source call sites require a dedicated follow-up slice covering DRM event FD registration, dispatch and teardown.
- Wayland protocol/server internals and Calloop feature/transitive dependency relationships were not exhaustively audited.
- No performance, latency, fairness, starvation, wakeup or failure-injection measurements were taken.
- No native dynamic-linkage or Fedora RPM closure was inspected.

## 7. Validation status

- Current direct manifest locations: inspected.
- Main compositor, Wayland, Session, Input and Desktop integration paths: inspected.
- KMS source details: follow-up required.
- Full workspace symbol inventory: pending.
- Build/tests/runtime/hardware validation: not performed.
