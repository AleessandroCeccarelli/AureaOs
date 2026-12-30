<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Session — Domain Device Access and Resource Ownership

**Status:** architecture contract for session-mediated device access by AureaOS domains. It defines resource ownership and lifecycle semantics, not new Rust APIs or an implementation. No code, build, test, CI, ISO or hardware validation was performed or authorized.

## 1. Decision

Aurea Session is the single authority for opening and registering device nodes governed by the active libseat session. It does not become a generic device manager and does not own domain behavior.

Each domain service owns its own device consumers, provider state, event processing, policy and teardown. It requests access through the one Aurea Session authority and retains responsibility for releasing every descriptor it receives.

The composition root supplies the same session authority to the consumers that require it. It does not distribute raw Seat ownership, duplicate session instances, or merge domain registries.

## 2. Current source evidence

The current `aurea-session` source provides:

- `AureaSession::open_device()`: opens a path through libseat only while the session is active.
- A libseat `Device` registration retained internally by AureaSession.
- A `SessionDevice` containing a duplicated owned file descriptor and a stable session registration ID.
- `SessionDevice::try_clone_fd()`: allows a consumer such as libinput to receive its own owned descriptor.
- `AureaSession::close_device()`: drops the passed SessionDevice and closes the matching libseat Device registration.
- `AureaSession::close_all_devices()`: attempts to close all registrations, with the documented precondition that consumers first stop and drop their descriptor duplicates.
- A best-effort Drop fallback for registrations still retained by the session.

The current Linux Input adapter implements `LinuxInputSession` and `AureaSessionInputAccess`. It opens through the shared `Rc<RefCell<AureaSession>>`, clones a descriptor for libinput, retains the associated `SessionDevice`, and returns the registration to AureaSession when libinput closes the descriptor.

The current compositor crate has no running DRM/KMS implementation or dependencies. The reviewed desktop entry point does not compose AureaSession or the AURORA Runtime. These source facts do not establish end-to-end production device access.

## 3. Resource ownership model

A session-managed open produces two related but distinct resources:

1. **libseat registration:** the original `libseat::Device`, retained by AureaSession. It represents the session authority's responsibility to close the device.
2. **consumer descriptor:** an owned descriptor duplicate supplied to the domain consumer. The consumer uses and closes this descriptor according to its own lifecycle.

The `SessionDevice` is the handoff/return token that connects the consumer's descriptor lifetime to the session registration. It is not a public device identity, persistent hardware identity or permission to share the descriptor with unrelated domains.

Required ownership rules:

- AureaSession owns the libseat Seat and original Device registrations.
- The domain consumer owns the descriptor duplicate it receives and all provider state built around it.
- The consumer must stop I/O and drop its descriptor duplicate before returning the corresponding SessionDevice registration for closure.
- AureaSession closes the original libseat registration only after the consumer has relinquished its duplicate.
- The composition root coordinates ordering; it must not take over a consumer's descriptor or silently close registrations while a consumer may still use them.
- Raw descriptors, device paths and kernel node names remain private platform details. They are not domain-level IDs or persistent settings.

Do not expose a raw Seat or unrestricted session map to Shell or unrelated services.

## 4. Domain boundaries

### 4.1 Input

Input owns device-neutral identity, capabilities, normalized events, keyboard policy and input device lifecycle. The Linux Input adapter owns libinput, udev interaction, Linux-specific event conversion and the libinput device descriptors it receives.

The current `AureaSessionInputAccess` is a concrete adapter boundary:
- libinput requests a device open through `LinuxInputSession`;
- the adapter opens through the shared AureaSession;
- it retains the SessionDevice registration while libinput owns the duplicate;
- libinput close returns the descriptor to the adapter, which closes the associated session registration.

Input must not create another Seat or use a descriptor opened by Display or Device Lighting as its own registration. If two domains independently require access to the same physical hardware, each domain must have an explicit supported interface and its own lifecycle; sharing a raw descriptor is not an implicit shortcut.

The current adapter removes the descriptor's raw-FD lookup after libinput closes the descriptor. If it cannot mutably borrow AureaSession, it moves the SessionDevice token into a separate pending-close collection; it does not restore the token under the now-recyclable raw FD. Pending tokens are flushed on the owner thread before a subsequent device open. A failed libseat close is consumed by AureaSession and retained there as an unresolved CloseFailed registration. If the adapter is destroyed while pending tokens remain, it logs their count; AureaSession remains the final owner of the original registrations and must account for them during explicit session cleanup. This is an interim recovery path: the adapter does not yet expose a structured close report or an explicit post-Libinput-destruction drain operation to the composition coordinator.

#### Input access-flag mismatch

The earlier raw-flag mismatch has been addressed at the provider boundary. `AureaSessionInputAccess::open_device()` now validates that libinput requests `O_RDWR | O_NONBLOCK` before translating the request to the typed `SessionDeviceAccess::ReadWrite` contract. Aurea Session independently verifies the access mode granted by libseat, establishes and verifies the shared `O_NONBLOCK` status flag before duplication, and guarantees close-on-exec descriptor handling. An incompatible or unconfigurable descriptor is rejected and rolled back through its original libseat registration. If rollback fails, the unresolved registration remains represented in Session.

This is implemented in source but has not been built or runtime-validated. The actual descriptor flags returned by each selected libseat backend remain a runtime verification item. No direct-open alternative is permitted.

### Input context destruction and close completion

The Linux Input backend now retains shared ownership of its session adapter for the full lifetime of the libinput context. Its explicit shutdown operation is valid only after the Calloop source has been unregistered. It then destroys the libinput context first, allowing libinput's close callbacks to return their descriptors and registration tokens, and only afterward asks the adapter to flush deferred closes and verify that its descriptor-to-registration map is empty.

A successful adapter result means all close callbacks observed by that adapter were completed successfully. A failed result is not Quiesced. Aurea Session remains the final owner of any unresolved original libseat registrations and its explicit cleanup must preserve those failures. The desktop composition root must retain the backend until source unregistration and shutdown outcome collection have completed.

### 4.2 Display and DRM/KMS

The future Display/DRM-KMS owner is responsible for DRM resources, modesetting, page-flip handling, rendering/device state and its own teardown. When it opens a session-managed DRM node, it must do so through the same AureaSession authority.

Display owns its duplicated DRM descriptor and all dependent resources. On pause or shutdown it must stop submissions and in-flight device operations, release dependent resources in a safe order, drop its descriptor duplicate, and return its SessionDevice registration before the coordinator acknowledges quiescence.

The current compositor boundary contains no active DRM/KMS owner. Therefore:
- no DRM participant is currently registered;
- no concrete DRM open/close API or descriptor-sharing design is approved here;
- the future implementation must establish the actual DRM resource graph before defining its teardown.

Display must not depend on Input to obtain device access, and Input must not own DRM lifecycle.

### 4.3 Device Lighting

Device Lighting remains independent of Input. Its Linux providers own protocol-specific handles, device observations and provider teardown.

Use AureaSession only when a concrete provider opens a device node governed by the active libseat session, such as a supported session-managed HIDRAW node. The provider owns its descriptor duplicate and returns its session registration after stopping I/O.

Sysfs attributes are not libseat-managed device nodes. They must not be opened through `AureaSession::open_device()`. Sysfs authorization and lifecycle remain a separate narrowly scoped platform mechanism. A provider using only sysfs is not a libseat participant solely because it controls a peripheral.

A mixed provider participates in session quiescence only for the resources whose access is actually managed by AureaSession. It must still manage its non-libseat resources under their own permission and shutdown contracts.

## 5. Access is not device policy or identity

Aurea Session answers a narrow platform question: may this owner open a session-managed device node now, and which registration must be closed later?

It does not decide:
- what the device means to Input, Display or Device Lighting;
- whether a device is supported by a domain protocol;
- which capabilities a domain should publish;
- how a domain identifies endpoints across hotplug or service restart;
- how user preferences map to hardware;
- how a domain normalizes events or handles commands.

Each domain creates and owns its own opaque runtime identities and generations. A session registration ID is only a local close-tracking identity. It must not be reused as Input device identity, Display output identity, Device Lighting endpoint identity or persistent preference key.

A physical device may expose multiple interfaces. Different services may observe the same physical device independently. That does not justify a shared global device registry unless a concrete second consumer and common lifecycle contract are first demonstrated.

## 6. Open, use and close lifecycle

For each session-managed device registration, the owner must preserve this semantic order:

1. Confirm the session is active and the consumer is permitted to request the device.
2. Open the device through the one AureaSession authority.
3. Retain the SessionDevice registration token in the same owner that manages the consumer descriptor.
4. Give the consumer only the owned descriptor it needs; do not expose the Seat.
5. On removal, pause or shutdown, stop new operations and quiesce in-flight I/O.
6. Stop or destroy the provider/context that owns the descriptor.
7. Drop every consumer-owned descriptor duplicate.
8. Return the matching SessionDevice token to AureaSession and close the original libseat registration.
9. Report release success only when the owner can prove that its descriptors and registration have been relinquished.

A consumer must not drop its SessionDevice token while continuing to use a descriptor duplicate. Conversely, dropping the duplicate alone does not close the original libseat registration.

If close fails or ownership is uncertain, report a failure to the coordinator and retain the resource state as unavailable/uncertain. Do not silently convert a logged error into successful quiescence.

The session's `close_all_devices()` is a final owner-level cleanup operation after consumers have stopped. It is not a substitute for each domain's normal teardown and must not be used to conceal leaked or still-active consumer descriptors.

## 7. Pause, resume and shutdown

### Pause

The session coordinator blocks new session-managed opens and invokes only currently registered consumers that own such resources.

Each domain:
- stops new device work;
- stops event dispatch or provider I/O that depends on the device;
- invalidates access-dependent handles and state;
- releases descriptor duplicates and associated SessionDevice registrations;
- reports Quiesced only after the release boundary is complete.

The coordinator performs the session acknowledgement only after all required participants report Quiesced, under the callback/deadline contract in documents 18, 20 and 25. Domain teardown must run outside the mutable session borrow used for libseat dispatch.

### Resume

Each domain independently reopens its required devices through the same AureaSession authority, verifies the interface and capabilities, creates fresh domain resource generations and publishes availability only after verification.

Old descriptors and stale domain handles are never reused. One domain's successful recovery does not imply another domain is ready.

### Shutdown

The composition root stops admission and coordinates service/consumer shutdown. Every consumer releases its own descriptors and returns its registration before AureaSession closes remaining registrations and is destroyed on its owner thread. The event source is removed before session destruction.

Normal shutdown ordering remains governed by document 24; startup rollback remains governed by document 23.

## 8. Error and ownership reporting

The boundary must preserve enough information to distinguish:
- session inactive or access not granted;
- device open failure;
- descriptor duplication failure;
- consumer I/O or provider failure;
- descriptor release failure;
- session registration close failure;
- owner/borrow conflict that prevents immediate closure;
- device removal or stale domain generation.

Raw errno, device paths and backend diagnostics remain private to platform logs. Domain-facing errors should express the domain-relevant outcome without exposing Linux implementation details.

A failed close must not be reported as successful release. If a consumer cannot prove it has stopped using a device, the coordinator must fail closed according to document 20.

## 9. Composition and dependency rules

- Aurea Session has no dependency on Input, Display, Device Lighting, Shell or AURORA Runtime.
- Domain services depend only on the narrow session-access capability they need, supplied by composition.
- The composition root owns the single session and injects access into concrete platform adapters.
- AURORA Runtime owns generic service start/rollback/stop; it does not own libseat registrations or raw descriptors.
- Shell consumes domain contracts and presentation state; it never receives raw session descriptors.
- No cross-domain descriptor sharing, global device registry, generic hardware manager or global event bus is introduced without a separate source-backed architecture decision.

The access boundary must not force AureaSession into `ServiceLifecycle: Send + Sync`. The libseat owner remains on its owner thread, as defined in documents 17 and 25.

## 10. Decisions intentionally left open

This contract does not choose:
- new Rust traits, structs, channels or access-token types;
- whether a future non-owner-thread consumer needs a narrow request/response mechanism;
- the final DRM resource graph and descriptor lifecycle;
- the composition-level participant adapter that invokes LinuxInputBackend::shutdown() only after Calloop has unregistered the Input source and aggregates its result with the other participant outcomes;
- the concrete session-managed Device Lighting provider;
- a shared device inventory, because no justified common lifecycle owner is established.

Resolve these only when the corresponding consumer is reconstructed. Do not add speculative APIs or move files during this architecture step.

## 11. Related contracts

- [Session Device Release, Revocation and Partial-Failure Contract](27-SESSION-DEVICE-RELEASE-REVOCATION-FAILURE.md)

- [Desktop Composition — Session Ownership](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Session Pause — Participant Inventory](19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Session Coordinator — Desktop Integration Boundary](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)
- [Device Lighting Linux Provider Boundary](13-DEVICE-LIGHTING-LINUX-PROVIDER-BOUNDARY.md)
- [Device Lighting Endpoint Lifecycle](14-DEVICE-LIGHTING-ENDPOINT-LIFECYCLE.md)
- [Input Service Boundaries](10-INPUT-SERVICE-BOUNDARIES.md)

No code, API, test, build, CI, ISO or hardware change is authorized by this document.


## 8. Private backend isolation — 30 December 2026

The current source has introduced a private backend module boundary under `aurea-session/src/session/backend/`:

- `backend/libseat.rs` owns the concrete `libseat::Seat`, translates native seat callbacks into Aurea `SessionEvent` values, and encapsulates native device handles.
- `backend/mod.rs` exposes only the private adapter and device wrapper to the parent Session module tree.
- `session.rs` owns AureaOS session state, stable registration IDs, participant-visible transitions and unresolved-close diagnostics; it delegates backend operations rather than storing `libseat::Seat` or `libseat::Device` directly.
- `session/device_access.rs` retains typed access-mode validation and descriptor flag policy at the Aurea Session boundary. It operates on the private backend device wrapper and does not depend directly on `libseat::Device`.

This is an isolation boundary, not yet a pluggable backend framework. There is still exactly one implementation, libseat. No public backend trait, runtime backend selector, second logind controller or descriptor-replacement API has been introduced. The Live profile's logind PauseDevice completion limitation remains unresolved and is not changed by this refactor.

The stable registration ID and descriptor-generation gap documented in [Unresolved Compositor Teardown, section 57](30-UNRESOLVED-COMPOSITOR-TEARDOWN.md) also remains open. This refactor does not claim ResumeDevice support.

No build, test, CI, ISO or hardware validation was performed.
