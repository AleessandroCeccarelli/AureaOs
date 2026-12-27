<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Trusted Wayland Input Method Endpoint — Ownership and Migration Contract

**Status:** source-backed architecture contract. The Shell private input-method-v2 client exists for compatibility, but the native Wayland server-side protocol endpoint is not implemented. The modern bounded text-insertion channel exists, but its production receiver is not connected.

## 1. Purpose

Aurea Shell owns the input-method client worker and text-insertion presentation. The compositor-side protocol endpoint must remain a narrowly scoped capability: only the Shell process receives the private connection, and ordinary Wayland application clients must not gain access to the privileged input-method control path.

The endpoint is a protocol transport boundary, not a generic IPC channel and not a replacement for the public Wayland display. The capability should be provisioned as an internal client of the existing display, not by creating a second server or event loop.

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

### Current transitional handoff

The transitional `CompositorService::take_trusted_input_method_connection()` transfers an optional UnixStream exactly once. `app.rs` receives it through a one-shot channel before announcing readiness, then starts the Shell `InputMethodClient`. This is a compatibility path, not the desired final ownership API. The Shell helper `commit_text_from_input_panel` has no repository call sites; the Emoji Picker uses the separate bounded text-insertion controller instead.

### Native Wayland server

The current `aurea-wayland` manifest depends on `wayland-server` and `wayland-protocols`, but does not declare `wayland-protocols-misc`. `WaylandCoreState` implements the initial `wl_compositor`, `wl_surface` and `wl_region` scaffolding and publishes one `wl_seat` global (`aurea-seat-0`) at version 5. That seat currently advertises an empty capability set; keyboard, pointer and touch resources are deliberately unavailable. Repository source search found no server-side implementation of `zwp_input_method_manager_v2` or `zwp_text_input_manager_v3`.

Therefore the existing Shell client cannot yet initialize against the native server: the `wl_seat` global exists, but the privileged input-method manager does not. This is a real protocol implementation gap, not a worker-lifecycle defect.

## 3. Ownership boundaries

| Concern | Authoritative owner |
|---|---|
| Public Wayland display, clients and protocol resource lifetime | `aurea-wayland` |
| Private input-method endpoint socket and its server-side protocol objects | Wayland protocol service, with explicit capability provisioning from composition |
| Logical keyboard aggregation and per-device pressed-key ownership | `aurea-input::KeyboardSeatState` |
| Linux libinput context, physical device discovery and session-mediated device descriptors | `aurea-input-linux` |
| Window identity, stacking and focused-window policy | `aurea-windowing::WindowingService` |
| Wayland `wl_seat` global/resources and protocol event translation | `aurea-wayland` protocol adapter, driven by Input-owned state |
| `zwp_text_input_v3` resources, committed text-input state and protocol focus notifications | `aurea-wayland` protocol adapter, with focus decisions supplied by Windowing |
| Input-method activation and text commit policy across the focused target | Input/Text protocol integration, with explicit Windowing focus input |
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
7. A failed or missing endpoint is an initialization failure only while Shell explicitly requires the legacy input-method availability client. It must not be treated as proof that text insertion itself is available or safe. Text insertion authorization and delivery must use the separate compositor-owned focus-generation contract; the private input-method connection is not an authorization substitute.
8. No text payload, credential or sensitive input state is logged as part of endpoint diagnostics.

## 4.1 Current domain ownership evidence

The repository already has a hardware-neutral `aurea-input` crate. Its `KeyboardSeatState` aggregates physical keyboard key ownership into one logical seat state, but it does not own Wayland resources or the full protocol seat. `aurea-input-linux` owns the libinput context, device discovery and session-mediated descriptor lifecycle. `aurea-windowing` owns window identity, stacking and focused-window policy and explicitly excludes protocol-resource ownership.

Therefore the Wayland adapter should own the protocol-facing `wl_seat` and text-input objects, while consuming logical input state from Input and focus decisions from Windowing through narrow contracts. Do not move Windowing focus into Input, do not move libinput into `aurea-wayland`, and do not create a second generic Seat manager in the composition root.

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

The server-side input-method manager alone is not sufficient for end-to-end text insertion. The compositor already publishes a `wl_seat`, but it currently has no capabilities. The compositor must provide the text-input-v3 side that establishes when an input method is activated for a focused client. The Shell client can create its input-method object before a text-input client is active, but the compositor must keep it inactive until a valid focused text-input exists. Do not advertise a manager global that cannot honor the protocol's activation and lifetime rules.

No placeholder global, fake activation event or unconditional Active state is acceptable.

## 7. Pinned API findings and preferred private-client design

The workspace pins `wayland-server 0.31.14` transitively through its Wayland stack. Its server API provides:

- `DisplayHandle::insert_client(stream, data)`, which inserts an already-connected Unix stream into the existing display and associates typed `ClientData` with that client;
- `GlobalDispatch::can_view(client, global_data)`, which controls whether a client is told that a global exists. Returning false also prevents a bind attempt as though the global did not exist;
- `Client::get_data::<T>()` and `ClientData` downcasting, allowing the global policy to distinguish a specifically provisioned internal client from ordinary listener clients.

The pinned `wayland-protocols-misc 0.3.12` contains server bindings for `zwp_input_method_v2` when its `server` feature is enabled. The pinned `wayland-protocols 0.32.13` contains server bindings for `wp::text_input::zv3` behind `server` and `unstable` features. The core `wl_seat` interface is provided by `wayland-server`.

**Preferred design:** create a `UnixStream::pair()` on the compositor owner thread. Insert one endpoint into the existing `WaylandServer` display using `DisplayHandle::insert_client` with a dedicated private-client marker implementing `ClientData`; transfer only the peer endpoint to Shell. The `zwp_input_method_manager_v2` global's `GlobalDispatch::can_view` checks that marker. Ordinary listener clients receive ordinary client data and cannot see or bind the privileged manager. This avoids a second Wayland display, filesystem socket naming and a second event loop.

The `wl_seat` global can be visible to ordinary clients as required by normal Wayland operation; the privileged input-method manager is the restricted global. The marker must be created and attached only by the internal provisioning path, never from client-supplied protocol data. The server must not infer privilege from PID/UID alone; the capability is the server-created client identity plus the unforgeable in-process marker.

The server-side `ClientData` trait in the pinned stack has default lifecycle callbacks, so a small marker type can use those defaults while remaining typed and downcastable. Before implementation, the exact trait import/re-export and the display-handle borrowing path must still be checked against the repository's pinned dependency graph.

## 7. Open architecture decisions

The pinned Rust protocol crates expose a more direct capability path than a second socket:

- `wayland-server 0.31.14` provides `DisplayHandle::insert_client(UnixStream, Arc<dyn ClientData>)`, allowing the server to insert an already-connected client into the existing display with explicit per-client data.
- The same version's `GlobalDispatch::can_view(client, global_data)` decides whether a global is advertised to a client; returning false hides the global and makes attempts to bind it fail as if it did not exist.
- `wayland-protocols-misc 0.3.12` provides the server-side `zwp_input_method_v2` bindings when its `server` feature is enabled.
- `wayland-protocols 0.32.13` provides server-side `wp::text_input::zv3` bindings behind `server` and `unstable`.
- The Wayland server now assigns a dedicated `PublicClientData` marker to clients accepted from its public listening socket. The private marker and provisioning path are intentionally not implemented yet; no privileged endpoint is exposed.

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


## 10. First implementation slice — public client identity

The first code slice introduces `aurea-wayland/src/client_access.rs` with a server-owned `PublicClientData` type implementing the pinned `wayland_server::backend::ClientData` trait. `WaylandServer::accept_pending` now attaches this typed marker instead of the previous untyped `Arc<()> `.

This is deliberately only the public-client classification boundary. The private marker, `UnixStream::pair()` provisioning and privileged-global filtering remain deferred until the server-side protocol owner and activation lifecycle are implemented. No private stream is created or transferred in this slice.


## 11. Core seat publication — first protocol slice

The native Wayland core publishes one `wl_seat` global named `aurea-seat-0`, at protocol version 5. The version is deliberately capped at the implemented release request; later protocol additions are not advertised.

At this stage the seat reports an empty capability set. Requests for pointer, keyboard or touch resources receive the protocol-defined `missing_capability` error. This is intentional: no pointer, keyboard or touch capability is advertised until its Input event path, resource lifecycle and focus delivery are connected. In particular, the presence of a logical `KeyboardSeatManager` alone is not proof that the Wayland keyboard protocol is ready.

The global and its resource dispatch are owned by `WaylandCoreState`; the small `seat/` module contains only the seat protocol constants and resource/state data types. The core state remains the single Display dispatch state, avoiding a second protocol-state owner or event loop.

This slice does not yet enable the Shell input-method flow. Keyboard capability, keymap delivery, keyboard focus, text-input-v3 and input-method-v2 activation remain dependent on the semantic keyboard pipeline and Windowing focus bridge.

## 12. Text insertion authorization is a separate boundary

Historical checkpoint: the Shell `InputMethodClient`, its private `zwp_input_method_v2` connection, and the associated availability projection have since been retired from the production source. The modern bounded `TextInsertionRequest` path remains separate and incomplete. They are not the final authority for delivering text. The desktop interoperability contract defines a separate bounded `TextInsertionRequest` path: the compositor validates a compositor-issued compound target generation (keyboard focus plus active text-input resource) and performs delivery in the same event-loop turn. That path must remain authoritative.

The input-method protocol must never be used to bypass that target-generation check. In particular, a cached Shell `Active` state or a protocol serial cannot authorize delivery to a possibly changed focus target. Do not wire the legacy `commit_string` helper as a substitute for the compositor-owned insertion provider.

Do not implement `zwp_input_method_v2` speculatively to unblock Desktop composition. Reintroduce a private input-method endpoint only after a concrete, approved Shell consumer and complete protocol ownership/lifecycle contract exist.

## 13. Compatibility client usage audit — 27 December 2026

A follow-up source search confirms that the current private input-method-v2 path is not a production text-insertion dependency:

- InputMethodClient::spawn is called only by Aurea-Shell/aurea-shell/src/app.rs.
- InputMethodClient::commit_text is called only by ShellRuntime::commit_text_from_input_panel.
- commit_text_from_input_panel has no repository call sites beyond its definition.
- InputMethodAvailabilityController is written by the compatibility client and exposed by the interaction channel, but no production reader of its snapshot was found.
- Emoji Picker insertion uses the separate TextInsertionController / TextInsertionReceiver request-response path. The receiver still has no production compositor consumer.

This changes the migration recommendation: do not implement zwp_input_method_manager_v2 and a private endpoint merely to preserve an unused compatibility client or unblock Desktop composition. The next code slice should retire the legacy Shell client, its one-shot stream handoff, and the now-unneeded availability projection together, after checking every remaining source consumer. It must not delete or weaken the modern bounded text-insertion contract.

The modern path remains incomplete. Its eventual provider must be compositor-owned, validate the compound live focus/text-input target generation, deliver through real text-input-v3 resources in the same event-loop turn, and return a bounded outcome. Until that exists, Emoji Picker insertion remains unavailable; no synthetic-key or clipboard fallback is permitted.

The preferred private-client capability design in sections 7 and 8 remains valid only if a future, explicitly approved Shell feature again requires a privileged input-method-v2 client. It is not a prerequisite for the current Desktop runtime composition.
\n## 14. Legacy compatibility path retirement — 27 December 2026\n\nThe following production code has been removed after repository-wide source-use inspection:\n\n- `Aurea-Shell/aurea-shell/src/input_method.rs` and its module declaration;\n- the `InputMethodClient` field, attach/stop methods, and uncalled direct commit helper in Shell runtime;\n- the one-shot `UnixStream` sender/receiver, worker-context capability, and `CompositorService::take_trusted_input_method_connection` hook;\n- `InputMethodAvailabilityController`, its `DesktopInteractionSender` / `DesktopInteractionReceiver` accessors, module export, and dedicated unit test.\n\nThe worker now publishes readiness after compositor owner-thread setup without an unrelated input-method stream handoff. Shell still stops its event loop and joins the compositor worker through the existing lifecycle path.\n\nThe `TextInsertionController` / `TextInsertionReceiver` contract remains in place. Its production receiver is still unimplemented; no claim of Emoji Picker text delivery, text-input-v3 support, or focus-generation validation is made. The private endpoint design in sections 7 and 8 is retained only as a future option if a concrete privileged protocol consumer is approved.\n