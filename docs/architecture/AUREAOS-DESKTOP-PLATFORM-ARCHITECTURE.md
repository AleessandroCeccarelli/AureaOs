<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Desktop Platform Architecture

- Status: approved product and architecture direction; implementation and hardware certification remain in progress.
- Product: AureaOS Roma 1.0.
- Base: Fedora Linux 45, x86_64.
- Native implementation: Rust.
- Desktop protocols: Wayland only.
- Compositor framework: Smithay.
- AureaOS renderer API: OpenGL ES 2 through EGL, using Smithay's maintained GL renderer.
- Software compatibility renderer: Smithay/Pixman, subject to performance validation.
- Vulkan: not part of the required desktop rendering path; existing Vulkan implementation is transitional and must be retired after the GLES path is integrated.
- Prohibited desktop dependencies: GNOME, KDE Plasma, Xfce, and other desktop-environment frameworks or session components.
- Prohibited display compatibility layers: X11 and XWayland.
- Prohibited desktop dependencies: any other desktop environment's compositor, shell, toolkit or session services.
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

1. Fedora official repositories (base and updates).
2. RPM Fusion Free.
3. RPM Fusion Nonfree.

RPM Fusion is an additional package source, not a replacement for Fedora. Free and Nonfree are enabled so that the project can evaluate and install software that Fedora does not distribute in its official repositories, including selected multimedia packages and proprietary hardware drivers.

Repository enablement does not mean every available package is installed. In particular:

- Proprietary GPU drivers are hardware-specific and must be selected only for the detected/targeted hardware and a supported kernel/driver combination.
- Codec packages are selected according to actual media requirements, licensing, patent and redistribution constraints.
- RPM Fusion packages retain their own licenses and provenance.
- Testing, development, COPR and arbitrary third-party repositories are not enabled by default in the stable image.
- Fedora and RPM Fusion package signature verification remains enabled. Repository signing keys are installed through the official RPM Fusion release packages; keys must not be bypassed or imported from unverified sources.

The ISO build hook enables the RPM Fusion Free and Nonfree release packages in the target root and refreshes repository metadata. This is a build-time image configuration step; it does not change the developer workstation's repositories.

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

### 4.2 Smithay integration layer

Smithay is the Rust framework used to integrate Wayland compositor protocols and Linux compositor backends.

Prefer Smithay and its maintained backend abstractions for:

- Wayland protocol handling and client/surface lifecycle.
- DRM/KMS output and device integration.
- GBM buffer integration where required by the selected presentation path.
- libinput events and input-device lifecycle.
- udev notifications and device discovery integration.
- libseat/session access.
- Output state and protocol publication.

The exact API coverage must be checked against the pinned Smithay version. When Smithay does not expose a required operation, add the smallest isolated adapter possible. Do not duplicate an entire backend to work around one missing API.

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

The selected baseline renderer for the AureaOS compositor is **OpenGL ES 2 through EGL**, using Smithay's maintained GL renderer integration and the Fedora/Mesa userspace implementation. This is the simplest supported direction for the current project and its broad hardware-compatibility objective. It does not introduce X11: the desktop remains Wayland-only.

Smithay's Pixman renderer is the only planned software-rendering fallback. It may be enabled only when its presentation integration is supported and measured performance is sufficient for a usable desktop. It is not a promise that every old computer will be responsive.

Vulkan is not a required platform capability and must not be required by the installer or desktop startup. The existing AureaOS Vulkan implementation is transitional: do not add features to it. First integrate GLES rendering and real DRM/KMS presentation. Then retire Vulkan-only code, dependencies, shader assets, Cargo features, installer checks and stale documentation in small, reviewable changes.

Prefer Smithay's EGL/GL, DRM/KMS, GBM, input and session abstractions wherever the pinned API supports the required path. Fedora/Mesa owns GPU drivers and userspace implementation. AureaOS must not build a second GPU driver stack or duplicate device/session management.

The compositor may:
- Initialize the renderer from the DRM device and EGL context provided by the selected Smithay backend.
- Query only the GL/EGL extensions and buffer formats required by the implemented path.
- Use DMA-BUF import, modifiers, direct scanout and explicit synchronization only as optional, capability-checked optimizations.
- Reduce blur, shadows, animation complexity and frame rate on constrained hardware.
- Report unsupported hardware or missing required EGL/GBM capabilities clearly.

The compositor must not:
- Require Vulkan loader, Vulkan 1.3, Dynamic Rendering or Synchronization2.
- Implement a parallel GPU inventory, driver loader, DRM manager, GBM allocator or session manager when Fedora/Smithay already provides the abstraction.
- Make multi-GPU rendering, direct scanout, HDR, DMA-BUF modifiers or explicit synchronization prerequisites for the first visible desktop.
- Silently switch to X11, XWayland or another desktop compositor.

DMA-BUF, modifiers, direct scanout and explicit synchronization remain optional optimizations, not prerequisites for the first visible desktop.

## 6. Hardware support: fifteen-year compatibility goal

AureaOS aims to run on a broad range of x86-64 computers, including systems approximately fifteen years old, as well as current hardware. This is a compatibility goal, not a guarantee that every computer from 2011 onward can provide hardware-accelerated Vulkan.

The supported set is capability-based, not a fixed vendor/model whitelist. Actual support depends on:

- CPU instruction set and performance.
- Available RAM and memory bandwidth.
- Kernel and firmware support in the selected Fedora release.
- Availability and maintenance status of the GPU's Linux driver.
- Vulkan API version and required individual Vulkan features.
- DRM/KMS output and presentation support.
- Display resolution, refresh rate and number of outputs.
- Input-device support through the Linux input stack.

### Support classes

- **Modern:** hardware Vulkan path with the current renderer feature set; full visual effects and multi-display configurations are subject to measured performance.
- **Legacy accelerated:** older GPU with a maintained Vulkan driver but without one or more modern renderer features; eligible only after the compatibility renderer is complete and physically validated.
- **Software Vulkan:** no suitable hardware Vulkan path, but lavapipe or another approved Vulkan software implementation can run the desktop. Effects and resolution may be reduced; performance is not guaranteed.
- **Unsupported:** no usable Vulkan implementation, no working Wayland/DRM presentation path, unsupported CPU/platform requirements, or insufficient resources to provide a usable session.

The project must not claim that a 2011-era machine is supported solely because it boots Linux or exposes a Vulkan loader. Certification requires a physical test with the actual Fedora kernel, driver, Vulkan features, display and input devices.

### Graceful visual adaptation

The UI must adapt to logical output size and scale reported by the platform. The compositor and shell should reduce optional workload on weaker hardware: disable expensive blur, shorten or simplify animations, avoid unnecessary off-screen effects, limit frame rate where appropriate and use efficient texture/resource lifetimes.

The desktop must preserve legibility, interaction correctness, focus visibility and accessibility at every tier. Reduced effects are preferable to a slow or unstable desktop. The system must not misrepresent unsupported controls as available.

A single 720p display is the initial legacy test profile. 1366×768 is the low-end laptop reference; 1920×1080/1200 is the standard profile. Higher resolutions, high refresh rates and multiple displays require separate certification.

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

- Fedora and RPM Fusion provide signed RPM packages for the base operating system, drivers, codecs, runtime libraries and selected system tools.
- RPM Fusion Free and Nonfree are enabled in the target image; package selection remains explicit and license-aware.
- Flatpak and Flathub are the primary distribution path for third-party graphical applications.
- AureaOS first-party applications and shell components are built and maintained by the project.
- Third-party application compatibility is evaluated individually. A Wayland-only session without XWayland and a Vulkan-only native compositor will not run every Linux application unchanged.

The desktop must not pull in a complete GNOME/KDE/Xfce session merely to obtain one utility or library. Prefer a standalone service or protocol-compatible tool.

## 9. Architecture and implementation rules

1. One file, one responsibility; keep modules small and cohesive.
2. Do not duplicate kernel, Fedora, Mesa, libinput, udev, libseat or Smithay responsibilities.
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
- [Vulkan Device Foundation](VULKAN-DEVICE-FOUNDATION.md) — renderer implementation details within the platform boundary.
- [Vulkan DMA-BUF Boundary](VULKAN-DMABUF-BOUNDARY.md) — optional buffer interoperability.
- [Universal Desktop and Technology Strategy](UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md) — toolkit, accessibility and interoperability.
- [Roadmap](../../ROADMAP.md) — current delivery order.
- [Application and Component Catalog](../product/APPLICATION-CATALOG.md) — product feature ownership.
