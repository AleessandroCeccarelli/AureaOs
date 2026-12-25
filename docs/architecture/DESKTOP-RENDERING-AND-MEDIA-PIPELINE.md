<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Rendering and Media Pipeline

**Architecture snapshot:** 4 December 2026; status note updated 10 December 2026.  
**Target:** AureaOS Roma 1.0, Fedora Linux 45 x86_64.  
**Validation status:** the source CI runs cited below are historical automated checks. During the December 7–8 session, the AureaOS desktop was observed running on the Lenovo without visible flicker. That is physical evidence of a visible desktop session, but the available record does not identify a matching ISO checksum/source commit or certify the complete DRM/KMS feature set. Broader output lifecycle, recovery, scaling and other-hardware validation remain open. A fresh KIWI build and structural validation must be recorded independently.

This document describes the architecture and implementation boundaries. Its dated source/CI references are historical snapshots; consult the current `main` source and the dated status note before treating a source detail as current. Older development notes previously accumulated in this file have been consolidated here so that removed renderers and superseded prototypes are not mistaken for active code.

## 1. Platform boundary

- Fedora supplies the Linux kernel, firmware, Mesa drivers, systemd/logind, udev, libinput, libseat, PipeWire and supported runtime libraries.
- AureaOS owns the native desktop, shell, compositor policy, visual identity and first-party application infrastructure.
- Wayland is the only desktop protocol. X11 and XWayland are not part of the target.
- AURORA defines compositor service ownership, runtime contracts and platform-adapter boundaries.
- OpenGL ES 2 through EGL, with GBM and DRM/KMS, is the selected compositor rendering and presentation path. There is no Pixman/software-renderer fallback and no Vulkan path.
- The target image is built from Fedora 45 official repositories only. No RPM Fusion, COPR, Flathub or other third-party repository/remotes are configured in the current Live image.

## 2. Live session and startup chain

The image definition is `tools/iso/fedora/config.xml`; the root configuration hook is `tools/iso/fedora/config.sh`.

The configured startup chain is:

1. KIWI NG creates a Fedora 45 UEFI Live image with GRUB2, dracut-kiwi-live, SquashFS and the KIWI overlay.
2. systemd starts `aurea-desktop.service` on tty1; the tty1 getty is masked to avoid competing for the graphical VT.
3. The service runs as the dedicated `aurea` account and opens the `aurea-desktop` PAM session.
4. `pam_systemd` registers the session with logind; `LIBSEAT_BACKEND=logind` selects the seat backend.
5. `aurea-live-session` waits up to 20 seconds for a DRM card node, then allows up to 5 seconds for udev to settle before starting `/usr/bin/aurea-desktop`; either timeout is reported and aborts startup.
6. The desktop composition root creates Aurea Shell and the native Wayland compositor.

A separate tty2 recovery console and `aurea-diagnose` command are installed for physical-console diagnosis. The service uses `Restart=no`: a compositor failure is left visible on tty1/journald and is not automatically relaunched into a restart loop. The independent tty2 recovery console remains available. These are source/configuration facts. The later December 7–8 Lenovo session confirms that the desktop was visible on the tested hardware; it does not certify every startup path or the current image artifact.

## 3. Graphics and presentation ownership

The target ownership path is:

`Linux DRM UAPI → Aurea Session → Aurea DRM resource inventory → Aurea Display / KMS runtime → Aurea Graphics (GBM/EGL/Mesa) → Aurea Compositor frame submission`.

AureaOS owns output policy, topology, modeset transaction state, page-flip
completion, scanout buffer retirement, rollback and device-removal sequencing.
Fedora supplies the kernel DRM interface and Mesa/GBM/EGL implementations.
These low-level interfaces are used directly; they are not delegated to
legacy compositor backend or another compositor framework.

The current implementation has not reached this target. The compositor still
uses legacy compositor backend for udev discovery, DRM device/notifier lifecycle, KMS surfaces
and presenters, and parts of GLES integration. Those components are scheduled
to be replaced by AureaOS services, not retained as compatibility adapters.
The new `aurea-drm` resource snapshot types are value contracts only and do
not yet perform KMS operations.

No claim is made here that legacy compositor backend has been removed or that native atomic KMS
presentation is complete. Hardware validation remains open.

## 4. Current visible desktop composition

The current source connects these elements to the AureaOS GLES output path:

- Default desktop wallpaper, loaded from the approved built-in JPEG asset; user wallpaper preferences are read by the desktop composition root.
- Mapped Wayland toplevel and popup surface trees.
- Native pointer/cursor rendering, with the approved Xcursor themes generated during image preparation and a built-in fallback pointer during warm-up.
- Native desktop context-menu artwork.
- Desktop selection outline and workspace transition/OSD artwork.
- Dock plate and Aurea launcher mark.
- Launcher panel material, Colosseum artwork, static search-field artwork and section headings.
- Launcher shutdown, restart and suspend controls, with pointer hit testing and semantic Shell actions.
- Generated Trash artwork and theme-aware Settings symbol assets.

The Colosseum PNG is Launcher artwork; it is not the current default desktop wallpaper. The built-in desktop wallpaper remains `aureaos-blue-flow.jpg`.

### Explicitly incomplete UI

The following must not be described as implemented:

- Launcher search input, search results or Quaero integration.
- Application grid, favorites and real application discovery.
- Quaero and Fides applications or their launch services.
- The left-side Launcher quick links (Settings, Quaero, Fides) as a complete interactive feature.
- Complete Dock application sections, running-application indicators/previews, system status and Quick Settings.
- Complete Settings workflows and all display/input configuration controls.
- General file/folder/application icon resolution and application launching.
- Full window-management behavior and complete keyboard navigation/focus restoration.

Static labels and artwork are presentation only. The power controls are the notable Launcher controls with source-level pointer-to-Shell action wiring; they still need physical interaction validation.

## 5. Asset pipeline

Human Interfaces owns the SVG/PNG masters and their licensing/provenance. Build-time tools rasterize the runtime assets; the compositor consumes bounded RGBA payloads from `/usr/share/aureaos/human-interfaces`.

The Fedora image hook currently generates/installs (including the full Fluent symbol set required by the compositor preload path):
- AureaOS Launcher mark.
- Colosseum Launcher relief for Light and Dark themes.
- Fluent Settings symbols.
- The complete retained Fluent semantic symbol subset used by context-menu commands and desktop interactions.
- Launcher power-action symbols.
- Trash icon states.
- Context-menu artwork.
- Light and Dark Xcursor themes.
- AureaOS-managed fonts.

The source masters for Quaero and Fides exist, but their application/runtime integration is not complete. Their presence in Human Interfaces does not mean either application is installed or functional.

## 6. Media and interoperability

The image includes Fedora-provided GStreamer Base, Good and Ugly Free plugin packages, PipeWire/WirePlumber audio services, and archive infrastructure selected in the KIWI package profile, along with libheif and TurboJPEG. FFmpeg is not selected or installed. The image hook validates required runtime packages and native library availability.

This is platform capability, not a claim that AureaOS has completed a graphical media browser, archive manager or codec UI. First-party applications and user workflows remain separate implementation work.

## 7. Build and validation gates

The repository contains:
- Fedora 45 KIWI image description and root configuration hook.
- Native desktop compilation in the target root.
- systemd/PAM/logind session integration.
- Runtime asset generation and installation.
- Runtime shared-library checks.
- Structural UEFI/GRUB/LiveOS/AureaOS payload validator: `tools/iso/validate-live-image.sh`.
- Recovery console and diagnostic script.

The latest completed source CI run is [47328768897](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47328768897), which passed Rust formatting, dependency audit, Fedora 45 media/desktop compatibility, and Fedora 45 build/test workspace including DRM/GLES checks. The additional tty2 getty enablement validation, including a ShellCheck quoting correction from the first attempt, is under CI in [run 47344433370](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47344433370).

That CI run did **not** execute the current KIWI prepare/create flow or boot an ISO. Validation remains separated into these gates:

1. Source CI and Fedora-native compilation.
2. KIWI `system prepare` and `system create`.
3. Structural ISO validation (UEFI El Torito, EFI FAT image, GRUB configuration, kernel/initramfs, KIWI Live module, SquashFS and AureaOS payload).
4. QEMU/OVMF UEFI boot.
5. Physical boot of the exact checksum-verified ISO on the target Lenovo.
6. Visible wallpaper, cursor movement, pointer input, Launcher/Dock and recovery-console checks on that machine.

Only completed gates may be marked successful. A green Rust CI run is not an ISO build, a boot test or hardware certification.


### Offline locale flag artwork

- Source SVGs are vendored under `Aurea-Design/flags/source/` from `lipis/flag-icons` under its MIT license; the upstream license is retained beside the sources.
- `tools/assets/render-locale-flags.sh` rasterizes all 13 locale markers to 48×36 premultiplied RGBA8 during image construction.
- Fedora `config.sh` installs the compact payloads under `/usr/share/aureaos/human-interfaces/flags/`; the running desktop does not need network access or an SVG decoder to display them.
- The flags are supplemental visual cues. Locale names and canonical BCP 47 tags remain authoritative, including distinct US and UK English entries.


## Architecture status correction — display backend migration

This document's earlier pipeline and source descriptions are a snapshot of the
existing implementation, not the approved long-term architecture. In
particular, references to legacy compositor backend DRM devices, GLES renderers, presenters,
swapchains or KMS lifecycle describe transitional code and must not be read as
a commitment to retain legacy compositor backend or to recreate it as an AureaOS framework.

The target flow is:

`Linux kernel + Fedora drivers/Mesa → AureaOS platform adapters → Aurea Session / Aurea DRM → AureaOS Display and KMS domain services → AureaOS compositor scene and presentation contracts`.

GBM and EGL remain platform graphics mechanisms supplied by the system stack.
AureaOS owns resource lifetime, capability decisions, display policy,
presentation state and recovery; it does not rewrite kernel drivers, Mesa,
GBM or EGL.

### Current source status (24 December 2026)

- `aurea-session` owns the libseat session and device registrations.
- The compositor's `DrmSession` wrapper uses that service for device access.
- `aurea-drm` provides the canonical `DrmDeviceIdentity` foundation.
- The opened-device manager uses AureaOS identity rather than legacy compositor backend
  `DrmNode`.
- The live udev discovery path still uses legacy compositor backend's `UdevBackend` and
  `DrmNode`.
- DRM device handles/notifiers, KMS surfaces and output presenters, and parts
  of GBM/GLES integration still depend on legacy compositor backend.
- The compositor still has legacy compositor backend protocol and render-element integration
  outside this specific DRM migration.

Accordingly, this is a partial ownership migration, not a native AureaOS DRM
backend and not a hardware qualification claim.

### Required correctness properties during migration

- Preserve seat filtering and add/change/remove semantics when replacing udev
  discovery; removal must still resolve identity after the device node
  disappears.
- Use `DrmDeviceIdentity` consistently across device, notifier, surface,
  GBM and renderer registries. A transient device path or framework node must
  not become a second source of identity.
- Retain the exact shared GBM device relationship required by the EGL display
  and framebuffer exporter; do not create independent allocators for one
  device.
- Keep asynchronous presentation completion tied to the correct output/CRTC.
  Never retire a scanout buffer on render success or timeout alone.
- On VT pause, hot-unplug or failed modeset rollback, release resources only
  after the kernel no longer depends on them. If that cannot be established,
  retain ownership and report the failure.
- Replace responsibilities with focused AureaOS contracts and services,
  rather than building a generic legacy compositor backend-shaped compositor inside AureaOS.

The detailed migration sequence and service ownership are maintained in
[AURORA Platform Adapters](AURORA/04-PLATFORM-ADAPTERS.md),
[AURORA Module Boundaries](AUREA-COMPOSITOR-MODULE-BOUNDARIES.md) and
the [AURORA Implementation Roadmap](AURORA/07-IMPLEMENTATION-ROADMAP.md).

### GBM ownership migration update (24 December 2026)

The compositor now declares `gbm 0.18.0` as a direct platform dependency.
Its GBM manager and GLES backend use the crate's `gbm::Device` type rather
than legacy compositor backend's allocator re-export. GBM receives a duplicated descriptor from
the Aurea Session-owned DRM registration; the session remains responsible for
the original device registration and close operation.

This removes legacy compositor backend from the GBM device type boundary, but does not complete
the graphics migration: EGL/GLES renderer construction and the KMS presenter
still use legacy compositor backend APIs. The GBM registry is also still keyed by the transitional
DRM node and must move to `DrmDeviceIdentity` together with the remaining
device/output registries. No build or hardware validation is implied by this
source-level change.

### GBM registry identity update (24 December 2026)

The GBM manager is now keyed by `aurea_drm::DrmDeviceIdentity`, not by
legacy compositor backend's `DrmNode`. The transitional Wayland lifecycle still receives
`DrmNode` from the existing discovery/presenter path, but resolves it through
the opened AureaOS DRM device before accessing GBM. The GBM manager itself no
longer imports legacy compositor backend identity types.

GBM receives its own duplicated descriptor via `AsFd::try_clone_to_owned`;
this avoids sharing or pretending that an `OwnedFd` is cloneable. Aurea
Session retains ownership of the original registered descriptor and its
close lifecycle. This is a source-level ownership change only; compilation
and hardware behavior remain unverified.


### DRM inventory service extraction (24 December 2026)

The discovered-device inventory implementation has moved from the compositor
into `aurea-drm/src/device_registry.rs`. `DrmDeviceRegistry`, `DrmDeviceInfo`
and `DrmDeviceRegistryError` now belong to the backend-independent AureaOS DRM
service, alongside `DrmDeviceIdentity`. Registration validation, lookup by
kernel device number or path, primary-device selection and removal semantics
are covered by unit tests in the service crate. The former compositor module path has been deleted. All consumers import the
AureaOS service directly; no compatibility re-export or legacy module remains.

This extraction does not yet replace the live legacy compositor backend Udev backend, `DrmNode`
keys in `WaylandState`, legacy compositor backend DRM device handles or DRM event notifiers. It
is a source-level ownership change; no compilation, CI or hardware validation
is claimed by this commit.
