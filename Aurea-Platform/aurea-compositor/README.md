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
- `scene`: bounded, immutable, renderer-neutral scene snapshots with product
  layers, logical bounds, clipping, opacity, surface commit generations and
  committed buffer offset/scale/transform metadata. `SceneManager` owns only
  scene publication state.
- `service/renderer_input`: exact-generation surface capture with an explicit
  renderer-use lease. The caller must complete the frame on the compositor
  owner thread after reads finish. Leased `wl_shm` buffers can be copied into
  owned pixel frames.
- `renderer`: bounded CPU composition of owned SHM snapshots into a BGRA frame.
  It is an initial/reference backend; EGL/GLES, DMA-BUF and KMS presentation
  are not connected.
- `WaylandCompositorService::render_software_scene`: refreshes mapped window
  scene input, leases and copies each SHM surface, releases its lease and
  returns a composed frame in memory.
- `WaylandCompositorService` exposes exact `wl_surface.frame` submissions and
  cancellations to the future scheduler. It completes callbacks only when the
  matching presentation is reported.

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

The scene producer now publishes mapped toplevel roots and their active
subsurface trees from Windowing and Wayland snapshots, preserving committed
bottom-to-top order and per-surface generations. Popup traversal and Shell
layers are not connected, and no renderer consumes the scene yet. The
compositor still lacks full scene traversal, frame scheduling, EGL/GLES
composition and the complete Display/KMS presentation path. Existing input,
window, output, Clipboard and drag-overlay bridges remain adapters around their
authoritative services; their presence does not claim a complete desktop
session.

Renderer and drag-overlay lease capture require the service to be created with
explicit `BufferUseLimits`; the default binding deliberately invents no
resource budgets. The Desktop composition root now supplies an explicit initial
policy (512 uses and 64 active leases per client; 8,192 uses and 2,048 leases
globally) through its resource policy module.

See [Compositor Foundation and Module Map](../../docs/architecture/AUREA-COMPOSITOR-FOUNDATION.md)
for the ownership map, implementation order and desktop-continuity goals.

Keep service policy in its owning AureaOS crates and protocol/platform
translation at narrow adapters. Do not reintroduce an external compositor
framework or reproduce one as a monolithic AureaOS-owned framework.
