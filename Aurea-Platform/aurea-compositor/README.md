# AureaOS Compositor

The compositor crate is being reconstructed as a focused owner-thread
coordinator over AureaOS-owned platform and domain services.

Current Rust modules provide:

- `event_loop`: the single Calloop event loop owned by the compositor thread.
- `wayland`: explicit registration and removal of duplicated Wayland listener
  and display descriptors.
- `service`: `WaylandCompositorService`, which owns the Wayland server,
  protocol state, event loop and source registrations as one runtime unit.
- `service/source_registry`: runtime-local opaque identities and explicit
  registration/removal for domain-owned Calloop sources on that same loop.
- `service/drag_overlay`: renderer-facing drag icon snapshots with an explicit
  renderer buffer lease. The renderer must complete each captured frame after
  it stops reading the icon buffer.

Domain adapters submit their concrete Calloop source and callback through
`WaylandCompositorService::register_source`; they do not receive or retain a
raw loop handle. The service can also issue a cloneable
`CompositorSourceControl` capability. It is owner-thread-only (the underlying
Calloop handle is not Send/Sync) and lets a callback explicitly unregister
another domain source during dispatch. The service removes all remaining
domain registrations before removing the Wayland registrations and ending the
runtime. Dropping the service performs the same cleanup. Registration is
rejected after shutdown.

Calloop 0.14.5's `LoopHandle::insert_source` accepts a concrete
`EventSource` and callback; its `RegistrationToken` is retained internally.
The public identity is a separate runtime-local value. Callback return and
error behavior remains defined by the supplied EventSource (in particular,
Calloop's `Generic` forwards callback errors into dispatch).

The current service installs only the initial `wl_compositor` global and
dispatches the native Wayland transport. It is not yet a production desktop
compositor: surface buffer lifecycle, input/seat delivery, window policy,
renderer integration, Display/DRM/KMS and Aurea Session composition remain
separate implementation blocks.

Keep service policy in its owning AureaOS crates and protocol/platform
translation at narrow adapters. Do not reintroduce an external compositor
framework or reproduce one as a monolithic AureaOS-owned framework.
