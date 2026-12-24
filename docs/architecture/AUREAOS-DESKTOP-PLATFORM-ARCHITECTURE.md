<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Desktop Platform Architecture

- Status: current product/platform reference; AURORA is the governing operating architecture.
- Product: AureaOS Roma 1.0.
- Base: Fedora Linux 45, x86_64.
- Native implementation: Rust.
- Desktop protocols: Wayland only.
- Rendering: OpenGL ES 2 through EGL using Fedora/Mesa, GBM and DRM/KMS.
- Compatibility: no X11 or XWayland layer is planned.

## 1. Product boundary

Fedora/Linux supplies the maintained platform foundation: kernel, drivers,
firmware, device interfaces, graphics drivers, system services and libraries.
AureaOS owns the desktop experience, runtime workflow, domain services,
compositor behavior, public APIs, policies and first-party applications.

AureaOS integrates through documented platform interfaces. It does not
reimplement kernel drivers, GPU drivers, device discovery, system service
managers or mature platform infrastructure.

## 2. AURORA operating model

[AURORA](AURORA.md) is the governing architecture for runtime composition,
service ownership, public contracts, adapters, lifecycle, resource safety and
the request/event workflow. Domain services own product behavior; adapters
translate platform mechanisms; the compositor owns Wayland desktop delivery
and scene presentation.

## 3. Platform foundation

The current platform uses:
- Linux kernel and maintained hardware drivers/firmware;
- udev and libinput for device discovery and normalized input;
- libseat/logind for session and device access;
- DRM/KMS and GBM for display configuration and buffer allocation;
- Fedora/Mesa EGL and OpenGL ES 2 for hardware rendering;
- PipeWire, systemd, D-Bus and NetworkManager for their respective platform
  responsibilities.

The platform reports capabilities. AureaOS decides how those capabilities
are used in the desktop and exposes user-facing policy through its services.

## 4. Compositor responsibilities

The AureaOS compositor owns:
- Wayland display and protocol integration;
- surface lifecycle, focus, stacking and window placement;
- desktop-level keyboard, pointer, touch and tablet routing;
- cursor behavior and scene composition;
- output layout, logical coordinates and frame scheduling;
- rendering/presentation coordination and compositor diagnostics.

It does not own general hardware inventory, input device policy, GPU drivers,
system updates, media decoding or device permission policy.

## 5. Shell and applications

The Shell owns the visible desktop surfaces: Dock, Launcher, Quick Settings,
notifications, status areas, menus, settings presentation and session UI.
Human Interfaces owns shared visual primitives and accessibility semantics.
First-party applications consume public APIs and shared UI components; they
must not embed compositor internals.

## 6. Graphics policy

OpenGL ES 2 through EGL is the selected hardware rendering path using the
Fedora/Mesa implementation. DRM/KMS and GBM provide the platform presentation
foundation. No software-renderer fallback is planned for Roma 1.0. Missing
required capabilities must be reported clearly rather than hidden by a
silent renderer switch.

The compositor must not create parallel GPU drivers, device discovery,
session management or buffer allocators. Optional optimizations such as
DMA-BUF modifiers, direct scanout and explicit synchronization remain
capability-checked optimizations.

## 7. Input and display policy

AURORA Input owns device identity, capabilities, lifecycle and input policy.
AURORA Display owns output identity, geometry, transforms, topology and
display policy. The compositor consumes these contracts and translates
desktop interactions to Wayland clients.

Hardware-reported capabilities remain authoritative. AureaOS must not expose
controls for unsupported features or invent device capabilities.

## 8. Compatibility and verification

Hardware support requires a usable DRM/KMS and GLES2/EGL presentation path.
Compatibility classes and physical acceptance criteria are defined in
[Hardware Requirements](HARDWARE-REQUIREMENTS.md). CI or a successful build
does not replace physical verification.

## 9. Authority

AURORA defines the system-wide service and runtime model. This document
defines the Fedora/AureaOS product boundary and desktop responsibilities.
Domain documents define detailed contracts. Current source, tests and recorded
hardware evidence determine implementation status.
