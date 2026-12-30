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

- `components/aurea-desktop/Cargo.toml` does not depend on `aurea-runtime`, `aurea-session` or `aurea-display`.
- `Aurea-Shell/aurea-shell/Cargo.toml` does not depend on `aurea-session` or `aurea-display`.
- The desktop entry point calls `app::run_with_keyboard_layout_manager`; it does not construct `AuroraRuntime` or call `AureaSession::open()`.
- `aurea-compositor` owns the Calloop loop and Wayland source adapter, but its manifest currently depends only on `calloop` and `aurea-wayland`; there is no DRM/Display event-source adapter in the compositor crate.
- `aurea-runtime` has no external dependencies and exposes a generic `ServiceLifecycle: Send + Sync` with synchronous `start()` and `stop()`.
- Runtime registration is closed once startup begins. Runtime startup follows declared dependencies; on a service start failure it stops the failing service and rolls back previously started services in reverse order.
- Shell's `ShellRuntime` and its `DesktopSession` are Shell lifecycle concepts. They are not the libseat-owning `AureaSession`.
- The compositor worker is created and joined by Shell. This worker lifecycle is not the AURORA service registry.

## 4. Important source/contract discrepancy

The current `AureaSession::open()` callback translates `SeatEvent::Disable` into a queued `SessionEvent::Pause`; it does not call `seat.disable()` inside the callback. `AureaSession::dispatch()` collects the queued transition, marks the session inactive and sets `disable_pending`; `acknowledge_disable()` is a separate operation that the future composition coordinator must call after collecting participant outcomes.

This is the deferred-acknowledgement primitive, not a production session coordinator. The owner-thread composition, participant inventory, bounded backend-specific failure policy and verified teardown outcomes are still missing. Keep the implementation and the target constraints in [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md) and [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md) distinct.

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


## 7. Session-backed DRM/Display event-source assembly

The current Desktop worker constructs `WaylandCompositorService`, creates one
`SessionOwner` on that worker, admits the primary DRM candidate through
Session, and passes the admitted descriptor identity/token into
`DisplayDeviceOwner::register`. The Display owner creates its
`DisplayDeviceRuntime`, initializes GBM from a duplicate of the admitted
descriptor, creates the KMS Calloop source, and registers it on the existing
compositor loop. The callback decodes complete kernel-event batches and
dispatches them through `DisplayDeviceRuntime::dispatch_kms_event`.

Teardown unregisters the DRM source before releasing GBM and the DRM wrapper
descriptor, and returns the original Session token only afterward. This is a
real composition-owned lifetime; it is not a second event loop or a compositor
dependency on Display.

The remaining Session integration gap is pause/resume coordination. The
current worker owns the Session source and Display owner but does not yet
coordinate Session Disable/Enable acknowledgements, participant quiescence,
or restoration of scanout after resume. Keep that work in the Session
coordinator contract, not in the DRM event callback.

The separate Display topology gap is also still open: Desktop has no
composition-owned multi-device `DisplayOutputRegistry`/topology coordinator
that joins discovery snapshots, KMS allocations, route plans and per-device
transition slots. The single-device event source must not grow into that
global manager.


## 8. Wayland runtime and worker status — 28 December 2026

The Desktop worker entry constructs `WaylandCompositorService` directly
and retains it on the compositor worker. It publishes the actual socket name
to Shell before waiting for the start gate, then dispatches the same runtime
with an explicit source-teardown callback. The DRM source registration and
Session owner are assembled inside this worker path; neither the runtime nor
its Calloop handles cross threads.

This closes the earlier factory/runtime mismatch for the worker entry path.
It does not prove that every legacy Desktop factory or wallpaper call site
has been migrated, nor does it complete Session pause/resume coordination.
Those remain separate source-audit items and must not be papered over by
restoring stale compositor factory symbols.


## 9. Display topology orchestration — remaining implementation boundary

The global/per-device ownership contract is recorded in
[Aurea Display — Global topology coordination](../AUREA-DISPLAY-TOPOLOGY-COORDINATION.md).

The platform pieces now exist independently: per-device discovery produces
`DisplayDeviceDiscoverySnapshot`; KMS route allocation produces
`DisplayDeviceKmsAllocation`; `DisplayTopologyInput::from_discovery_allocations`
joins them; `DisplayRouteTransitionPlan::prepare` reconciles the desired
snapshot against the logical output registry; and each
`DisplayDeviceRuntime` admits a device-scoped plan.

The Desktop composition path currently registers one primary DRM device and
dispatches its events, but it does not own the global
`DisplayOutputRegistry` or an orchestrator that drives those platform pieces.
The registry is currently supplied by callers to Display methods. The next
Display implementation must first define the lifetime and owner of the global
registry and the per-device owner collection. It must not place multi-device
topology state inside `DisplayDeviceOwner`, which represents one DRM device.

The published-resource transaction is implemented inside Display, including
the `ResourcesCommitted` retirement gate. It is not yet called by a Desktop
route-publication path because that path does not exist. Do not claim the
transition pipeline is live until discovery, allocation, route planning,
resource preparation, KMS submission/completion, output publication,
coordinated resource commit and retirement are wired in order.

No build, test, CI, ISO or hardware validation was performed or authorized
during this architecture/refactoring step.

## 10. DRM hotplug composition — 30 December 2026

Desktop now constructs the seat-scoped `DrmCardMonitor` before the initial
DRM inventory scan and registers a duplicate of its socket on the existing
compositor Calloop loop through `DrmHotplugOwner`. The readiness callback
only drains typed udev observations into a bounded queue. It does not mutate
Display owners, Session registrations or KMS resources.

The worker consumes queued events in
`run_until_with_post_dispatch_and_source_teardown`, after all readiness
callbacks have returned. It refreshes the seat inventory, compares the active
owner's canonical `DrmDeviceIdentity`, and begins removal only for an
explicit matching Remove observation or when the authoritative inventory no
longer contains that identity. Queue overflow is represented as a mandatory
full-rescan condition rather than silently dropping events and trusting a
partial queue. Because a lost Remove/Add pair makes descriptor continuity
ambiguous even if Linux reuses the same device number, overflow also forces
the active owner through teardown and fresh Session admission.

A removed device currently enters the existing `DisplayDeviceOwner::shutdown`
sequence. That sequence unregisters the DRM source, recovers pending event
routes and retries completed-framebuffer retirement, but it does not yet
execute the dedicated blocking atomic scanout-disable operation. If active
outputs, targets, mode blobs or framebuffer guards remain, Display close
rejects the operation and the owner must remain retained. Replacement
admission is therefore not guaranteed until physical scanout disable and
logical output retirement are integrated. This remains a single-active-primary
policy; it does not activate additional GPUs or publish replacement Wayland
outputs.

No build, test, CI, ISO or hardware validation was run.


## 11. Desktop detached scanout retirement coordinator — 30 December 2026

The per-device Desktop owner now exposes an ordered retirement boundary for
outputs whose physical scanout has already been disabled and whose exact
Display detach evidence was returned by KMS.

`retire_detached_scanout_output` consumes the single-use mode-detach evidence,
retires the detached CRTC mode blob, destroys the GBM/KMS framebuffer guards
through Display's retained guard registry, and only then completes logical
output retirement. A retry path uses Display's retained detached-output
records and does not recreate or replay the consumed detach evidence.

The batch boundary validates non-empty, unique output-generation pairs before
resource mutation, consumes each exact mode-detach proof, retires the shared
framebuffer queue once per physical target, and calls
`complete_output_retirement_batch` only after all resource-retirement
operations succeed. A retry batch follows the same order using retained
Display state. This preserves the distinction between physical detach,
resource destruction and logical topology retirement.

The worker's active-device removal path now performs the ordered transaction:
it snapshots the exact published output generations, prepares a KMS disable
batch from the current descriptor-scoped physical snapshot, runs TEST_ONLY,
submits the blocking atomic disable, and passes the returned one-shot detach
proofs to the batch retirement coordinator. Display retires mode blobs and
framebuffer guards before removing logical outputs and generations. The
worker rechecks that no output remains published before closing the device
through Session.

The same transaction is used during final compositor teardown. If the DRM
descriptor is already unavailable, the physical snapshot or atomic disable
cannot be completed, or any resource retirement fails, teardown remains
blocked and the owner is retained for the existing recovery path. A udev
Remove event is still not treated as proof that scanout has stopped. This
path does not yet provide automatic recovery after a physically vanished
device; it deliberately fails closed rather than releasing resources without
detach evidence. Replacement admission happens only after successful owner
teardown and fresh Session admission.

No build, test, CI, ISO or hardware validation was performed.

## 12. Retry-safe multi-CRTC mode-blob retirement — 30 December 2026

A batch of physical scanout detach proofs is now consumed by Display as one
two-phase mode-retirement operation. Display first validates the complete
proof set and every active CRTC mode owner, reserves retirement capacity, then
moves all selected mode guards into its retained retirement queue before
attempting destruction of any blob.

If destruction fails on one CRTC, the remaining CRTC mode guards are already
owned by the retirement queue and their detached-target records are marked as
retirement-started. Desktop retry can therefore visit the entire original
output-generation batch: already destroyed mode blobs are idempotently
accepted, while retained blobs are retried by exact CRTC/blob identity. The
worker retains the batch identity after physical disable and never submits a
second disable transaction for that already-detached batch.

This closes the partial-consumption hole where an early mode-blob destroy
failure could previously leave later one-shot detach proofs unconsumed and
then dropped. Framebuffer retirement and final output-generation retirement
remain ordered after successful mode-blob retirement. No build, test, CI, ISO
or hardware validation was performed.
