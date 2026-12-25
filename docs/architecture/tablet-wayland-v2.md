# AureaOS native tablet-v2 server

## Ownership

AureaOS owns tablet device identity, tool lifecycle, pad state, focus policy and
event delivery. The wire format is the upstream Wayland tablet-v2 protocol
provided directly by `wayland-protocols = 0.32.13`; AureaOS does not define a
private replacement protocol and does not delegate tablet policy to legacy compositor backend.

The existing `server/tablet.rs` is the input-side state machine. Its
`NativeTabletProtocol` queue is not yet a Wayland server implementation:
queued events must not be described as delivered to clients.

## Protocol object graph

- One server global: `zwp_tablet_manager_v2`.
- One `zwp_tablet_seat_v2` per client that requests the compositor seat.
- Tablet resources are announced on that tablet seat.
- Tool resources are announced on that tablet seat and retain stable physical
  tool identity across proximity transitions.
- Pad resources are announced on that tablet seat; each pad owns its groups,
  buttons, rings, strips and (where exposed by the negotiated protocol
  version) dials.
- Resource ownership is client-scoped. Destroying a client resource must not
  destroy the physical device or another client's resource.

## Event delivery invariants

1. A newly announced tablet and tool send their descriptive events followed by
   their respective `done` event before dynamic input events.
2. Tool input is delivered only to the client owning the tablet tool's current
   focused surface. Tablet focus is independent of pointer focus.
3. Proximity-in is followed by the initial motion when position is available.
4. Tip-up and every held-button release precede proximity-out.
5. Axis/button updates for one hardware sample are terminated by one tool
   `frame` event. Timestamps use the protocol's millisecond clock domain.
6. Pad initialization publishes groups and their controls, mode count and
   initial mode before dynamic pad events. Pad key events preserve their
   semantic Linux key code; they are not reinterpreted as mode buttons.
7. Device removal sends protocol removal notifications, releases active state,
   and invalidates only resources belonging to that physical device.
8. Client destruction removes only that client's protocol resources and
   subscriptions.

## Implementation sequence

1. Register the tablet-v2 manager global and implement manager/seat resource
   creation and destruction.
2. Add per-client seat resource tracking and initial inventory publication.
3. Publish tablet and tool descriptors from AureaOS device metadata.
4. Implement tablet-tool focus, cursor requests, event delivery and frame
   batching.
5. Implement pad groups, modes, buttons, rings, strips and dials.
6. Connect hotplug/removal and client teardown to the resource registry.
7. Only after the AureaOS server is operational and verified, remove the
   legacy compositor backend tablet-manager global/delegation and its state.

## Current repository boundary

The native input path and AureaOS tablet event queue already exist, including
tablet-pad key normalization. The queue currently has no Wayland resource
consumer. legacy compositor backend's tablet-manager state/delegation is still present in the
compositor and remains the currently advertised protocol implementation.
Therefore steps 1-7 above are pending; no claim of working native tablet-v2
client delivery is made by this design record.
