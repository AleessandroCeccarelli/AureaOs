<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Desktop Platform Architecture

- Status: product and transitional implementation reference. The system-wide target architecture is governed by [AureaOS Native Framework Architecture](AUREAOS-NATIVE-FRAMEWORK-ARCHITECTURE.md); Smithay-specific integration below describes the current migration baseline, not the final framework.
- Product: AureaOS Roma 1.0.
- Base: Fedora Linux 45, x86_64.
- Native implementation: Rust.
- Desktop protocols: Wayland only.
- Current compositor integration: Smithay (transitional; scheduled for complete removal after replacement of its responsibilities).
- Renderer API target: OpenGL ES 2 through EGL using Fedora/Mesa. The current integration uses Smithay; the target integration is AureaOS-owned.
- Software rendering fallback: not implemented and not part of the target architecture.
- Prohibited desktop dependencies: GNOME, KDE Plasma, Xfce, and other desktop-environment frameworks, compositors, shells, toolkits or session services.
- Prohibited display compatibility layers: X11 and XWayland.

## 1. Product boundary: Fedora is the platform, AureaOS is the desktop

AureaOS is a Fedora-based Linux distribution with an original desktop environment and first-party applications. Fedora is the operating-system foundation. AureaOS is the user experience built on top of that foundation.

The product boundary is intentional:

- Fedora/Linux discovers and initializes hardware, loads kernel drivers and firmware, exposes device interfaces, manages system services, and supplies maintained userspace libraries and drivers.
- AureaOS decides what the user sees, how the desktop behaves, how controls respond, how windows and panels are arranged, and which first-party functions are offered.
- AureaOS integrates with Fedora services through documented APIs and protocols. It must not recreate those services inside the desktop.

The set-top-box analogy is the product test: AureaOS should present its interface on any display and supported computer without knowing the internal design of each monitor, GPU or motherboard. The platform reports capabilities; AureaOS adapts its layout and rendering workload to them.

This does not mean the compositor can avoid rendering. The AureaOS compositor must compose Wayland surfaces and present frames. It must do so through the Linux graphics stack and reusable libraries, not by replacing kernel drivers, Mesa, device managers or session infrastructure.

## 2. Fedora foundation and repositories

Fedora is the maintained base distribution and remains responsible for the kernel, kernel modules, firmware, system services, package management, security updates and supported hardware drivers.

 The AureaOS image enables:

1. Fedora 45 official repositories (base and updates) only.

No RPM Fusion, COPR, Flathub or other third-party repository is enabled in the current Live image. Fedora RPM package signature verification remains enabled. Flatpak is included as Fedora-provided infrastructure, but no external Flatpak remotes are configured. This keeps the initial image's package provenance simple while the AureaOS desktop and first-party application infrastructure are being completed.

## 3. Native AureaOS implementation

All first-party AureaOS desktop, shell, system-service and graphical-application code is written in Rust unless a narrowly justified exception is approved and documented.

Rust does not mean rewriting every dependency in Rust. AureaOS uses established system components and libraries where appropriate, including the Linux kernel, Mesa, EGL/GLES implementation, PipeWire, systemd, NetworkManager, libinput, libseat and other Fedora-provided infrastructure.

The desktop must not depend on a pre-existing desktop environment or its framework:

- No GNOME Shell, Mutter, GNOME services or libadwaita dependency.
- No KDE Plasma, KWin, KDE Frameworks or Plasma services.
- No Xfce session, panel, settings daemon or Xfce libraries.
- No other desktop environment as a runtime foundation.

General-purpose Rust crates and Linux system libraries are permitted when they are not desktop-environment dependencies and their license, maintenance, security and runtime costs are acceptable.

AureaOS Human Interfaces owns the visual language and the shared native UI component library. The toolkit is a first-party Rust implementation/evaluation area; a completed native toolkit must not be claimed until its controls, layout, text, input, accessibility and rendering integration exist.

## 4. Layered responsibility model

### 4.1 Fedora/Linux platform

The platform owns:

- Linux kernel, kernel drivers and device firmware.
- Hardware discovery and kernel device enumeration.
- DRM/KMS device and connector interfaces.
- Mesa and vendor OpenGL ES/EGL userspace drivers.
- EGL implementation and system graphics libraries.
- libinput device event processing.
- udev device notifications.
- libseat/logind session and device access.
- systemd services, D-Bus, NetworkManager, PipeWire/WirePlumber and other base services.
- Package installation, updates, signing and system security policy.

AureaOS may query platform capabilities through supported APIs. It must not implement a parallel GPU inventory, driver loader, hardware database, input driver, session manager or service manager.

### 4.2 Transitional Smithay integration

The current compositor uses Smithay to integrate Wayland protocols and Linux compositor backends. This is implementation status only. Smithay is not the final framework and must not own AureaOS domain policy, public contracts or long-term service state.

The target architecture is defined by [AureaOS Native Framework Architecture](AUREAOS-NATIVE-FRAMEWORK-ARCHITECTURE.md): AureaOS-owned runtime, domain services, adapters, resource lifecycle, compositor and Wayland server. The current Smithay usage is not yet fully isolated; migration must progressively move each responsibility behind explicit AureaOS-owned boundaries. The intended final boundary confines any temporary Smithay bridge to the compositor until it can be removed. New services and public APIs must not acquire Smithay dependencies.

Existing Smithay functionality may continue to be used until its AureaOS replacement is complete. Do not remove a working path prematurely, and do not duplicate kernel, driver, Mesa or maintained Linux infrastructure.

### 4.3 AureaOS compositor

The compositor owns only the responsibilities necessary to deliver the AureaOS Wayland desktop:

- Wayland display and protocol integration.
- Surface lifecycle, stacking, focus, window placement and workspace policy.
- Pointer, keyboard, touch and tablet event interpretation at desktop level.
- Cursor presentation and AureaOS pointer behavior.
- Scene composition and frame scheduling.
- Output layout and logical coordinate mapping.
- OpenGL ES/EGL rendering and presentation integration.
- Diagnostics for compositor-owned failures.

The compositor does not own GPU driver discovery, kernel modesetting implementation, firmware, device permissions, input drivers, media decoding, system updates or general hardware inventory.

### 4.4 AureaOS shell and UI

The shell owns the visible desktop experience:

- Desktop background and desktop items.
- Dock, launcher, task switching and workspaces presentation.
- Quick Settings, notifications, status area and system menus.
- Window chrome and desktop-level interaction surfaces.
- Settings and user preferences.
- Accessibility presentation and user-facing controls.
- First-run experience, lock-screen UI and session actions.

AureaOS Human Interfaces owns shared Rust-native controls, layout primitives, typography integration, themes, design tokens, accessibility semantics and reusable patterns. The same controls must be reused across the shell and first-party applications.

### 4.5 First-party applications and services

Aurea Wallet, Fides, Quaero, Aurea Store, Aurea Time and the other applications/services described in the product catalog retain their documented ownership. They use shared AureaOS UI components and documented desktop APIs; they do not embed or recreate compositor internals.

## 5. Graphics policy: OpenGL ES first, platform-managed

The selected baseline renderer for the AureaOS compositor is **OpenGL ES 2 through EGL**, using the current Smithay GL integration during migration and the Fedora/Mesa userspace implementation. This is the simplest supported direction for the current project and its broad hardware-compatibility objective. It does not introduce X11: the desktop remains Wayland-only.

**GLES2/EGL is the selected compositor renderer and presentation API.** The current presentation path is integrated through Smithay; the target path is owned by AureaOS. AureaOS does not plan a Pixman or other software-renderer fallback. Hardware without a working GLES2/EGL + DRM/KMS path is unsupported for Roma 1.0; the system must report the missing capability rather than silently switching rendering APIs.

OpenGL ES 2 through EGL is the active and sole selected hardware renderer. Preserve the working DRM/KMS, GBM and DMA-BUF behavior while transferring ownership from the transitional Smithay integration to AureaOS-native components.

Until each migration slice is replaced, the current Smithay integration may continue to provide EGL/GL, DRM/KMS, GBM, input and session abstractions. The target AureaOS framework uses the native platform interfaces through isolated AureaOS adapters. Fedora/Mesa owns GPU drivers and userspace implementation. AureaOS must not build a second GPU driver stack or duplicate device/session management.

The compositor may:
- Initialize the renderer through the currently selected backend adapter; the long-term renderer contract and resource lifecycle are owned by AureaOS.
- Query only the GL/EGL extensions and buffer formats required by the implemented path.
- Use DMA-BUF import, modifiers, direct scanout and explicit synchronization only as optional, capability-checked optimizations.
- Reduce blur, shadows, animation complexity and frame rate on constrained hardware.
- Report unsupported hardware or missing required EGL/GBM capabilities clearly.

The compositor must not:
- Start the compositor without a usable DRM/KMS device or silently continue after required EGL/GLES context creation, GBM allocation or presentation fails.
- Implement a parallel GPU inventory, driver loader, DRM manager, GBM allocator or session manager when Fedora/Smithay already provides the abstraction.
- Make multi-GPU rendering, direct scanout, HDR, DMA-BUF modifiers or explicit synchronization prerequisites for the first visible desktop.
- Silently switch to X11, XWayland or another desktop compositor.

DMA-BUF, modifiers, direct scanout and explicit synchronization remain optional optimizations, not prerequisites for the first visible desktop.

## 6. Hardware support: fifteen-year compatibility goal

AureaOS aims to run on a broad range of x86-64 computers, including systems approximately fifteen years old, as well as current hardware. This is a compatibility goal, not a guarantee that every computer from 2011 onward has a maintained GLES driver or sufficient performance.

Support depends on CPU architecture, RAM, Fedora kernel, firmware, maintained Mesa/vendor driver, EGL/GLES capabilities, buffer formats, DRM/KMS presentation, display and input devices. Certification requires physical testing with the actual target hardware and Fedora image.

### Support classes

- **Hardware accelerated:** EGL/GLES initializes on the selected DRM device, required formats are supported and real presentation is validated.
- **Legacy accelerated:** an older maintained GLES implementation works with a reduced feature set and is physically validated.
- **Unsupported:** no usable GLES2/EGL + DRM/KMS presentation path, unsupported CPU/platform requirements, or insufficient resources for a usable session.

The current Live session requires x86_64 and a usable DRM/KMS + GLES2/EGL path. There is no completed installer or hardware certification workflow yet. The compositor performs authoritative EGL/GLES and presentation checks at runtime; only physical boot can establish compatibility on a specific machine.

### Graceful visual adaptation

The compositor should adapt effect quality, animation complexity, blur, shadows, frame pacing and optional display features to measured capabilities. Readability, focus visibility, input correctness and accessibility must not be sacrificed.

## 7. Input and display experience

Linux and the platform input stack discover devices and provide normalized events. AureaOS owns desktop behavior and settings.

- Mouse, touchpad, keyboard, touchscreen, stylus/tablet and supported gestures must coexist.
- Connecting one device must not invalidate another.
- AureaOS defines pointer appearance, initial position, acceleration preferences exposed by the platform, cursor themes, shake-to-enlarge behavior and desktop context menus.
- The platform supplies output modes, physical dimensions where available, scale-related information and hotplug events.
- AureaOS owns logical layout, window placement, UI scale policy and user-facing display controls.
- Monitor-specific hardware behavior remains with kernel drivers and Fedora services.

If the platform does not expose a control or capability, AureaOS must explain its unavailability rather than inventing a hardware implementation.

## 8. Package and application model

- Fedora's official repositories provide the signed RPM packages for the base operating system, drivers, codecs, runtime libraries and selected system tools.
- No RPM Fusion or other third-party RPM repositories are enabled in the current image.
- Flatpak is included as platform infrastructure, but no Flathub or other third-party Flatpak remote is configured in the current image.
- AureaOS first-party applications and shell components are built and maintained by the project.
- Third-party application compatibility is evaluated individually. A Wayland-only session without XWayland will not run every Linux application unchanged.

The desktop must not pull in a complete GNOME/KDE/Xfce session merely to obtain one utility or library. Prefer a standalone service or protocol-compatible tool.

## 9. Architecture and implementation rules

1. One file, one responsibility; keep modules small and cohesive.
2. Do not duplicate kernel, Fedora, Mesa, libinput, udev or libseat responsibilities. Smithay is transitional integration, not a platform service owner.
3. Use stable upstream APIs and protocols before writing custom adapters.
4. Add a new dependency only for a concrete requirement; document why it is needed.
5. Keep experimental features isolated and disabled until validated.
6. Do not create a service/daemon when a session-scoped component is sufficient.
7. Keep hardware-specific policy out of visual UI components.
8. Keep product policy out of low-level driver and resource management.
9. Do not report a feature as working until it is integrated and verified on its intended path.
10. Do not run builds or tests during an explicitly documentation-only or implementation-free audit phase.

## 10. Delivery order

The immediate priority is to produce a visible, usable desktop, not to expand the platform stack.

1. Audit and simplify existing compositor/backend code against the responsibility boundaries in this document.
2. Establish the Rust-native Aurea Human Interfaces toolkit foundation.
3. Produce a real Wayland desktop surface with background and visible pointer.
4. Complete the pointer/input block: mouse, touchpad, touchscreen, tablet, gestures, cursor themes and context menu.
5. Add dock, launcher, window management, panels and notifications.
6. Integrate display configuration and remaining desktop settings.
7. Add first-party applications and advanced system services in product-priority order.
8. Certify hardware tiers, image boot and update behavior.

Do not expand into advanced GPU interop, HDR, multi-GPU routing or optional visual effects before the basic desktop is visible and reliable.

## 11. Documentation authority

This document defines the platform/compositor/shell boundary. Related documents must remain consistent:

- [Fedora Base](FEDORA-BASE.md) — image and package repositories.
- [Hardware Requirements](HARDWARE-REQUIREMENTS.md) — capability-based support tiers and certification.
- [Desktop Rendering and Media Pipeline](DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md) — current GLES2/EGL migration status and rendering ownership.
- [Technical Reference Boundaries](TECHNICAL-REFERENCE-BOUNDARIES.md) — external specifications and dependency boundaries.
- [Universal Desktop and Technology Strategy](UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md) — toolkit, accessibility and interoperability.
- [Roadmap](../../ROADMAP.md) — current delivery order.
- [Application and Component Catalog](../product/APPLICATION-CATALOG.md) — product feature ownership.


## 12. Shared application platform API

AureaOS system experiences are platform services, not per-application features. First-party and third-party applications must use documented AureaOS APIs for notifications, appearance/accessibility, window/workspace integration, credentials, files, devices, search and system installation/update workflows as those contracts become available.

The existing `Aurea-APIs/aurea-desktop-api` crate is the canonical technology-independent contract boundary. It is shared by the shell and desktop components and is being extended with application-facing, versioned metadata and capability contracts. Do not create a second competing API crate. The API crate must remain independent of Smithay, the compositor renderer and a specific UI toolkit.

The API architecture, security model and developer contract are defined in [AureaOS Application API Architecture](AUREAOS-APPLICATION-API-ARCHITECTURE.md) and [Application Developer Guide](../development/APP-DEVELOPER-GUIDE.md). The Rust manifest and capability types are initial foundations only: no external SDK release, IPC transport, authenticated runtime identity, permission broker, installer integration or complete service provider set is claimed.
