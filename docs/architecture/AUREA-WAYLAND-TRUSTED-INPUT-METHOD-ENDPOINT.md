<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Trusted Wayland Input Method Endpoint — Ownership and Migration Contract

**Status:** source-backed architecture contract. The Shell client exists; the native Wayland server-side protocol endpoint is not implemented. This document does not claim that a private endpoint or input-method global is currently available.

## 1. Purpose

Aurea Shell owns the input-method client worker and text-insertion presentation. The compositor-side protocol endpoint must remain a narrowly scoped capability: only the Shell process receives the private connection, and ordinary Wayland application clients must not gain access to the privileged input-method control path.

The endpoint is a protocol transport boundary, not a generic IPC channel and not a replacement for the public Wayland display.

## 2. Verified current implementation

### Shell client

`Aurea-Shell/aurea-shell/src/input_method.rs` implements `InputMethodClient`:

- receives an already-connected `std::os::unix::net::UnixStream`;
- constructs `wayland_client::Connection::from_socket`, without consulting `WAYLAND_DISPLAY`;
- binds the first advertised `wl_seat`;
- binds `zwp_input_method_manager_v2` and creates the input-method object;
- performs an initial registry roundtrip before reporting readiness;
- publishes Active/Inactive/Unavailable state to Shell;
- serializes text commit requests against activation/deactivation under its shared state lock;
- shuts down the private stream and joins its client worker on Drop.

The current Shell startup path receives this optional stream before compositor readiness, starts the Shell runtime, releases the compositor start gate, and only then starts the private client so its initial registry roundtrip can be dispatched.

### Shared legacy handoff

The transitional `CompositorService::take_trusted_input_method_connection()` transfers an optional UnixStream exactly once. `app.rs` currently receives it through a one-shot channel before announcing readiness. This is the current transport handoff, not the desired final ownership API.

### Native Wayland server

The current `aurea-wayland` manifest depends on `wayland-server` and `wayland-protocols`, but does not declare `wayland-protocols-misc`. Its `WaylandCoreState` implements only the initial `wl_compositor`, `wl_surface` and `wl_region` scaffolding. Repository source search found no server-side implementation of `zwp_input_method_manager_v2` or `zwp_text_input_manager_v3`, and no `wl_seat` global implementation in the current core state.

Therefore the existing client cannot yet connect successfully to the new native Wayland runtime. The absence is a real protocol implementation gap, not a worker-lifecycle defect.

## 3. Ownership boundaries

| Concern | Authoritative owner |
|---|---|
| Public Wayland display, clients and protocol resource lifetime | `aurea-wayland` |
| Private input-method endpoint socket and its server-side protocol objects | Wayland protocol service, with explicit capability provisioning from composition |
| Seat identity and input-device policy | Input domain |
| Focused text-input client, text-input protocol state and input-method activation policy | Input/text-input protocol domain, with explicit integration to Windowing/Input |
| Text insertion request/result semantics | Text Services API |
| Shell input-method client thread and UI availability state | Aurea Shell |
| Private endpoint connection handoff and startup ordering | Desktop composition / worker lifecycle |
| Event-loop source registration and owner-thread dispatch | `aurea-compositor` runtime |

The compositor runtime may host the event loop and own its source registrations. It must not absorb input policy, seat policy, text insertion semantics or Shell UI state.

## 4. Security invariants

1. The private connection is transferred only to the intended Shell client through a one-shot owner-controlled handoff.
2. The private endpoint must not be discoverable through the ordinary public application connection path unless an explicit authorization model is separately approved.
3. The server must validate protocol object ownership and client lifetime; possession of an ordinary public Wayland connection is not proof of trusted Shell identity.
4. The endpoint must not expose raw file descriptors, Seat handles or backend objects through domain-neutral APIs.
5. The private connection must be closed on startup rollback, Shell client failure and compositor shutdown.
6. Readiness is not published until the endpoint has been created, its required globals are available, and the private capability has been transferred successfully.
7. A failed or missing endpoint is an initialization failure for configurations that require native text insertion. It must not be replaced by an unauthenticated public socket fallback.
8. No text payload, credential or sensitive input state is logged as part of endpoint diagnostics.

## 5. Lifecycle contract

The intended startup ordering is:

1. Construct the Wayland protocol server and the required input-method/seat protocol owners on the compositor worker thread.
2. Create and bind the private endpoint under the approved access-control policy.
3. Create the private client connection pair.
4. Transfer only the client side to Shell through the one-shot capability handoff.
5. Publish compositor readiness only after the transfer succeeds.
6. Start the Shell runtime and release the compositor start gate.
7. Start the Shell input-method client and complete its registry roundtrip while the compositor event loop is dispatching.
8. On shutdown, stop and join the Shell input-method client before destroying the server-side protocol objects and endpoint.

Failure before step 4 must close both endpoints and fail startup without publishing readiness. Failure after transfer must request compositor shutdown and join the worker; it must not detach the owner thread.

The endpoint server must share the compositor's single owner-thread event loop. Do not introduce a second event loop or move server protocol objects across threads.

## 6. Protocol implementation prerequisites

Before implementation, inspect the exact pinned protocol XML and generated server API for:

- `wl_seat` global version, capability events and resource lifecycle;
- `zwp_input_method_manager_v2` bind/create/destroy semantics;
- `zwp_input_method_v2` Activate, Deactivate, Done, Unavailable and commit request semantics;
- the corresponding text-input-v3 server-side relationship and focused-client lifecycle;
- protocol error behavior for invalid object ownership, stale focus and unsupported requests.

The server-side input-method manager alone is not sufficient. The compositor must provide the seat global and the text-input side that establishes when an input method is activated for a focused client. Do not advertise a manager global that cannot honor the protocol's activation and lifetime rules.

No placeholder global, fake activation event or unconditional Active state is acceptable.

## 7. Open architecture decisions

The pinned Rust protocol crates expose a more direct capability path than a second socket:

- `wayland-server 0.31.14` provides `DisplayHandle::insert_client(UnixStream, Arc<dyn ClientData>)`, allowing the server to insert an already-connected client into the existing display with explicit per-client data.
- The same version's `GlobalDispatch::can_view(client, global_data)` decides whether a global is advertised to a client; returning false hides the global and makes attempts to bind it fail as if it did not exist.
- `wayland-protocols-misc 0.3.12` provides the server-side `zwp_input_method_v2` bindings when its `server` feature is enabled.
- `wayland-protocols 0.32.13` provides server-side `wp::text_input::zv3` bindings behind `server` and `unstable`.
- The current Wayland server accepts public clients using `Arc<()> ` as client data, so it has no typed distinction yet between ordinary accepted clients and an explicitly provisioned internal client.

**Preferred direction for implementation:** retain the one existing Wayland Display and create a private `UnixStream::pair()`; insert the server end through `DisplayHandle::insert_client` with a dedicated, unforgeable in-process client-data marker; transfer only the peer end to Shell. Gate `zwp_input_method_manager_v2` advertisement with `GlobalDispatch::can_view` against that marker. Ordinary socket clients receive the ordinary client-data marker and cannot see or bind the privileged global. This avoids a second Display/event loop and makes the capability identity explicit in server-owned client data.

This is a source-backed design direction, not implemented code. Before adopting it, verify the exact `ClientData` trait implementation requirements and ensure the private client is tagged before any registry request can be dispatched. The public `wl_seat` global may remain visible to ordinary clients; the privileged input-method manager must not.

Remaining decisions:
- which Input/Text Services owner supplies seat and focused text-input state;
- how text-input-v3 client resources, focus changes and input-method activation are coordinated without placing policy in `aurea-compositor`;
- how endpoint readiness and teardown outcomes are represented without recreating `CompositorCreateInfo`.

The one-shot capability model remains mandatory. A private socket name alone is not an authorization mechanism.

## 8. Required implementation order

1. Verify the pinned XML and server-side generated APIs for the exact protocol versions.
2. Assign `wl_seat`, text-input-v3 and input-method-v2 protocol ownership to the appropriate Wayland/Input/Text domains.
3. Define the private endpoint access-control and capability provisioning contract.
4. Implement the server-side protocol state machine in small modules, preserving protocol resource ownership and focus-generation identity.
5. Integrate the endpoint with the compositor's existing owner-thread event loop and source registry.
6. Replace the legacy `CompositorService` stream accessor with a narrow startup capability result only when the Shell/Desktop caller can consume it without a universal constructor bundle.
7. Retire the legacy handoff only after the new endpoint is connected and its shutdown/rollback paths are complete.

No build, test, CI, ISO or hardware campaign is authorized during this architecture reconstruction phase.

## 9. Source evidence

- `Aurea-Shell/aurea-shell/src/input_method.rs`
- `Aurea-Shell/aurea-shell/src/app.rs`
- `Aurea-APIs/aurea-desktop-api/src/lib.rs`
- `Aurea-Platform/aurea-wayland/src/core.rs`
- `Aurea-Platform/aurea-wayland/src/server.rs`
- `Aurea-Platform/aurea-wayland/Cargo.toml`
- `Aurea-Platform/aurea-compositor/src/service/runtime.rs`
- `docs/architecture/AURORA/26-COMPOSITOR-WORKER-MIGRATION-CONTRACT.md`

The contract is based on static source inspection. No build or runtime behavior is claimed.
