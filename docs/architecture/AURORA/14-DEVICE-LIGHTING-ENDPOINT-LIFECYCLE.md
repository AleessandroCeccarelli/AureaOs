<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Device Lighting — Endpoint Identity and Lifecycle

**Status:** domain lifecycle decision and implementation specification.
This document completes the endpoint lifecycle semantics before service
implementation. It does not claim that lifecycle management is implemented.
No build, test, CI, ISO or hardware validation is authorized.

## 1. Ownership

Device Lighting is the sole authority for the lifecycle and state of lighting
endpoints. A Linux provider reports observations and performs verified
hardware operations; it does not own the public endpoint registry.

Input, Display, Settings, Shell and the compositor are not lifecycle owners.
They may consume read-only projections or request operations through the
Device Lighting contract. They must never retain provider handles, Linux node
paths or raw device descriptors.

The AURORA runtime owns service startup, provider construction/registration
and shutdown ordering. It does not own endpoint policy or duplicate the
service's registry.

## 2. Identity model

The current `DeviceLightingId(u64)` is an opaque endpoint identifier, not a
physical hardware identity and not a persistent user preference key.

The completed contract must distinguish:

1. **Physical observation:** a provider's private, temporary reference to a
   kernel device/interface. Paths, devnode names, bus addresses and raw FDs
   remain private and may change.
2. **Service instance:** one running incarnation of the Device Lighting
   service. A restart creates a new instance.
3. **Endpoint identity:** one public lighting endpoint discovered and owned
   during a service instance.
4. **Endpoint generation:** the current valid incarnation of that endpoint's
   capabilities and access. A generation changes whenever prior references
   must no longer authorize operations.
5. **Persistent preference identity:** a separate, optional user-facing
   identity that requires an explicit stability and privacy policy. It is not
   the runtime endpoint ID.

### Required rules

- An endpoint ID is allocated by Device Lighting, never by a provider or
  consumer.
- Endpoint IDs are unique and never reused within a service instance.
- IDs are not persisted and are not derived from serial numbers, sysfs paths,
  HIDRAW node names, VID/PID or keyboard Input IDs.
- Every service restart invalidates all IDs from the previous instance.
  Consumers must obtain a fresh snapshot after reconnecting.
- Every endpoint reference used for a command or state query carries the
  service-instance identity and current endpoint generation, directly or
  through an equivalent opaque handle.
- A generation mismatch fails closed as a stale/unavailable endpoint. It
  must never be silently rebound to a newly discovered device.
- A hot-unplug followed by replug creates a new endpoint identity. Do not
  infer that the reconnected device is the same physical unit unless a
  separate approved identity policy can prove that safely.
- Session pause/resume invalidates access-dependent generations. After resume,
  the provider must reacquire access and revalidate the interface before a
  fresh generation becomes available.
- Persistent settings must not use runtime IDs. Their future key must be
  explicitly designed and must not expose hardware serials by default.

### Contract impact

The present `DeviceLightingId(u64)` alone is insufficient to express all
stale-reference rules. Before implementation, the public API review must
choose one of two equivalent representations:

- an opaque endpoint reference containing service instance, endpoint identity
  and generation; or
- an opaque endpoint identity plus an explicit generation token required by
  every operation.

Do not add both representations or expose raw counters unnecessarily. Choose
one canonical representation and use it consistently for commands, queries,
snapshots and lifecycle events. This document does not prematurely choose
field layouts or Rust names.

## 3. Endpoint state machine

The service owns the following externally meaningful states:

| State | Meaning | Commands |
|---|---|---|
| Discovered | Provider observed a candidate; verification is incomplete | Not exposed as controllable |
| Available | Interface, capabilities and required access have been verified | Allowed within advertised capabilities |
| Unavailable | Previously known endpoint cannot currently be accessed or verified | Rejected; no optimistic writes |
| Removed | Endpoint lifetime has ended | Permanently rejected |

Candidate discovery may remain private to the adapter/service. A device is
not published as an available lighting endpoint merely because udev reports
it, a keyboard input node exists, or its product ID is recognized.

### Allowed transitions

- Candidate -> Available: interface and capabilities verified; required
  permissions/access established.
- Candidate -> discarded: no supported lighting interface or insufficient
  evidence. No user-visible endpoint is published.
- Available -> Unavailable: session pause, permission loss, transport error,
  provider failure that makes state untrustworthy, or temporary interface loss.
- Unavailable -> Available: access reacquired, device/interface identity
  revalidated, capabilities re-read, and a new endpoint generation issued.
- Available -> Removed: physical removal or definitive loss of the endpoint.
- Unavailable -> Removed: removal confirmed while access is unavailable.
- Removed is terminal. Reappearance creates a new endpoint identity.

A capability change that does not invalidate endpoint identity is published
as a new verified profile revision. If the change invalidates outstanding
references or changes the addressable endpoint set, increment the endpoint
generation and require consumers to reconcile their snapshot.

No transition may silently move an endpoint from Unavailable to Available
without revalidation.

## 4. Discovery and publication

Discovery is a two-stage process:

1. **Observe:** the Linux adapter receives a candidate add/change/remove
   observation and retains its private provider reference.
2. **Verify:** the appropriate provider inspects the actual interface,
   supported attributes/report descriptor, access permissions and available
   controls. It constructs a verified profile.

Only after verification does Device Lighting allocate the public endpoint
identity and publish Available.

The adapter must distinguish physical device, interface and logical lighting
endpoint. One physical device may expose multiple independent interfaces or
lighting endpoints. A single interface may expose multiple zones. Do not
collapse these into one guessed device capability.

Duplicate observations must be reconciled by the provider's private
observation identity and current generation. They must not create duplicate
public endpoints. Provider-specific keys remain private and ephemeral.

A full discovery snapshot is authoritative for reconciliation. Hotplug events
are change notifications, not the only source of truth.

## 5. Commands and stale-operation behavior

Every command is validated by the owning service before provider dispatch:

1. The endpoint exists and is Available.
2. The supplied service instance and endpoint generation are current.
3. The command passes domain-level validation.
4. The capability and requested zone are present in the current verified
   profile.
5. The required authorization/access remains valid.
6. The provider rechecks its private handle and interface state before I/O.

If any check fails, the provider is not called.

### Ordering

- Commands targeting one endpoint are serialized by the owning service.
- Commands for independent endpoints may progress independently.
- A command submitted after Unavailable or Removed is rejected immediately.
- If removal or generation invalidation races with an in-flight command, the
  service must prevent subsequent commands from using the old generation.
- The result of an interrupted write may be indeterminate. Do not claim that
  hardware state was unchanged or that the command definitely failed if the
  device may have applied it before disconnect.
- After an indeterminate result, mark the endpoint Unavailable and require
  revalidation plus a fresh snapshot before further writes.
- A successful write is not automatically a verified hardware read-back.
  Report only what the provider can authoritatively confirm.

The current provider trait is synchronous. Do not add asynchronous command
queues, retry loops, generic cancellation tokens or a universal command bus
until a concrete provider's I/O and runtime integration require them. Any
blocking I/O must nevertheless have a bounded strategy and must not stall the
desktop event loop.

## 6. Events and snapshot reconciliation

Device Lighting is the sole producer of its public lifecycle events. The
provider reports observations to the service; it does not emit user-facing
events directly.

The minimum semantic event set is:

- EndpointAvailable: a verified endpoint became available.
- EndpointProfileChanged: its verified capabilities/zones/profile changed.
- EndpointUnavailable: commands are temporarily rejected.
- EndpointRemoved: its lifetime ended and its identity is permanently invalid.
- EndpointRevalidated: an unavailable endpoint has passed verification and
  has a new valid generation.

These are semantic names, not an instruction to create a separate transport
or one Rust file per event.

Each event must carry the endpoint reference valid for that event, a service
instance identity, generation and monotonically ordered sequence within the
documented service stream. Removed events identify the retired generation;
they do not authorize subsequent commands.

The service must provide a full snapshot query. Consumers use it:
- at initial subscription;
- after reconnect or service restart;
- after event queue overflow or detected sequence gap;
- after an indeterminate command result;
- after an adapter/provider recovery.

Lifecycle notifications are bounded. On overflow, the consumer is told that
reconciliation is required; silently dropping a removal and continuing with
stale state is forbidden. Do not introduce a global AureaOS event bus for this
service.

## 7. Session pause, resume and shutdown

### Pause

When Aurea Session reports that the seat is inactive:

1. Stop dispatching new commands that require session device access.
2. Invalidate access-dependent endpoint generations immediately.
3. Mark affected endpoints Unavailable.
4. Cancel or drain in-flight provider operations according to their bounded
   I/O contract.
5. Release duplicated descriptors, watches and session registrations in the
   correct ownership order.
6. Publish the resulting unavailable state from Device Lighting.

A sysfs provider follows its own authorization mechanism; it must not pretend
that sysfs access is a libseat descriptor. It must still react to any platform
power/permission state that makes its observation unreliable.

### Resume

1. Re-establish the required access through the correct authority.
2. Reconcile a fresh discovery snapshot.
3. Re-read capabilities, zones and current hardware state.
4. Allocate fresh endpoint generations/references.
5. Publish only verified Available endpoints.

No command queued before pause may be replayed automatically after resume.
User intent must be submitted again against the new endpoint reference.

### Shutdown

1. Stop accepting new commands.
2. Mark the service as stopping and invalidate public endpoint references.
3. Stop provider discovery watches.
4. Cancel/drain bounded in-flight operations.
5. Release provider-owned descriptors and resources.
6. Unregister providers from AURORA runtime.
7. Complete shutdown only after owned resources are released.

The runtime coordinates this order; the Device Lighting service remains the
owner of endpoint invalidation and provider lifecycle semantics.

## 8. Error semantics

At minimum, callers must be able to distinguish:

- unknown endpoint;
- stale service instance or endpoint generation;
- temporarily unavailable endpoint;
- permanently removed endpoint;
- unsupported capability or zone;
- invalid command value;
- permission denied;
- provider I/O failure;
- indeterminate result after interrupted I/O.

Do not flatten these cases into a generic failure if the caller needs to
decide whether to refresh the snapshot, request permission, or stop using the
endpoint. Raw errno, sysfs paths, HID reports and device-node details remain
private diagnostics, not public domain errors.

The current `LightingError` does not yet distinguish stale reference,
temporary unavailability, removal and indeterminate outcome. That is a
documented contract gap to resolve in the API review before implementation.

## 9. Implementation boundary and sequence

Do not implement the manager or Linux provider until these semantics are
reviewed against the current AURORA runtime composition and the existing
provider trait.

The next authorized architecture tasks are:

1. Decide the canonical endpoint reference representation and error taxonomy.
2. Decide whether provider discovery is snapshot-only plus adapter wakeups,
   or whether the concrete Linux monitor requires a narrow provider event
   interface. Do not expose udev types in the public API.
3. Map the existing AURORA runtime's actual registration, readiness and
   shutdown contract before choosing where the service is composed.
4. Map session pause/resume ownership and the exact callback/order boundary.
5. Approve the smallest service manager responsibilities and file structure.
6. Only then make the public Rust contract changes and implement one
   lifecycle block at a time.

No new crate, transport, generic device manager, event bus or persistence
schema is authorized by this specification.

## 10. Explicit non-goals

- Persistent hardware identity inferred from serial numbers or device paths.
- Automatic replay of lighting commands after reconnect.
- Treating Input identity or keyboard events as Device Lighting identity.
- Keeping stale endpoints alive after session loss or unplug.
- Exposing raw Linux errors or provider handles in the public API.
- Building a generic hardware manager for unrelated services.
- Starting build, test, CI, ISO or hardware qualification during architecture
  reconstruction.
