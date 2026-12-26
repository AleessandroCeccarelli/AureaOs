# AureaOS Compositor

The compositor crate is being reconstructed as a focused owner-thread
coordinator over AureaOS-owned platform and domain services.

Current Rust modules provide:

- `event_loop`: the single Calloop event loop owned by the compositor thread.
- `wayland`: explicit registration and removal of duplicated Wayland listener
  and display descriptors.
- `service`: `WaylandCompositorService`, which owns the Wayland server,
  protocol state, event loop and source registrations as one runtime unit.

The current service installs only the initial `wl_compositor` global and
dispatches the native Wayland transport. It is not yet a production desktop
compositor: surface buffer lifecycle, input/seat delivery, window policy,
renderer integration, Display/DRM/KMS and Aurea Session composition remain
separate implementation blocks.

Keep service policy in its owning AureaOS crates and protocol/platform
translation at narrow adapters. Do not reintroduce an external compositor
framework or reproduce one as a monolithic AureaOS-owned framework.
