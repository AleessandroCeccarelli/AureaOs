# AureaOS Compositor

The previous compositor implementation has been removed so the compositor can
be reconstructed around AureaOS-owned services and the new architecture.

This crate is intentionally an empty architectural boundary. It does not
provide a running Wayland compositor yet. Rebuild it in focused modules with
explicit ownership for Wayland protocol resources, input delivery, display
management, KMS transactions, rendering and window lifecycle.

Do not reintroduce an external compositor framework or reproduce one as a
monolithic AureaOS-owned framework. Keep service policy in the corresponding
AureaOS crates and protocol/platform translation at narrow adapters.
