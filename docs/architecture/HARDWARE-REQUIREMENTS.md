<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Roma 1.0 — Hardware Requirements and Compatibility Policy

## Purpose

AureaOS targets a broad range of x86-64 computers. Compatibility is determined by the complete platform: Fedora kernel and firmware, CPU, memory, maintained graphics driver, EGL/OpenGL ES implementation, DRM/KMS presentation, display and input devices. A GPU model or the presence of a graphics loader alone is not proof of support.

The selected and sole supported hardware-rendering path is **OpenGL ES 2 through EGL**, using the device-owned GBM allocator and DRM/KMS presentation. No Pixman/CPU software-renderer fallback is planned for Roma 1.0. Hardware without a working GLES2/EGL + DRM/KMS path is unsupported; the compositor must report the missing capability rather than silently switching renderers.

AureaOS remains Wayland-only. It will not add X11, XWayland, GNOME, KDE or X11 compatibility paths to make unsupported hardware appear supported.

## Platform baseline

- **Distribution:** Fedora Linux 45, x86_64 for Roma 1.0.
- **CPU architecture:** x86-64. Do not impose x86-64-v3 as a blanket requirement without a demonstrated dependency requirement.
- **Memory:** 8 GiB is the practical target for the full desktop and ordinary applications. A reduced session on 4 GiB is an investigation target, not a certified configuration.
- **Firmware and kernel:** use Fedora-supported kernel and firmware packages. AureaOS does not ship a parallel kernel-driver stack.
- **Display:** at least one usable DRM/KMS output through a Fedora-supported kernel driver.
- **Session access:** Fedora logind/libseat integration.
- **Graphics API:** EGL with OpenGL ES 2.0 minimum for the baseline renderer. Higher GLES versions and optional extensions are capability-gated; never assume their presence from a GPU name.

These are design targets, not certification claims. A configuration is supported only after the exact hardware/driver/output combination passes physical validation.

## Graphics compatibility classes

| Class | Platform capability | AureaOS behavior | Support statement |
|---|---|---|---|
| GLES accelerated | Maintained driver provides EGL, GLES 2.0+, required texture/import operations and a working DRM/KMS presentation route | Native legacy compositor backend GLES renderer; optional effects depend on measured capabilities | Primary target; certify per tested hardware/driver |
| GLES constrained | GLES works but optional formats, modifiers, extensions or performance are limited | Use conservative formats and disable optional effects; avoid assuming direct scanout or explicit sync | Compatibility target; not certified by GPU family name |
| Unsupported graphics | No usable GLES2/EGL path or no compatible DRM/KMS presentation route | Report the specific missing capability; do not silently switch to another graphics backend or X11 | Not supported |
| Unsupported | No usable EGL/GLES path and no validated software renderer/presentation path, or resources are insufficient for a usable session | Report the specific missing capability; do not silently switch to another graphics backend or X11 | Not supported |

Pixman availability in legacy compositor backend or the dependency graph does not make it an AureaOS renderer. It is not part of the Roma 1.0 graphics contract and must not be added as a fallback without a new explicit product decision.

## Fifteen-year hardware objective

The project will investigate computers from approximately 2011 onward. Age alone is not the acceptance test.

- Prefer maintained kernel drivers and Mesa implementations supplied by Fedora.
- Evaluate the actual EGL display, GLES version/extensions, renderable formats, GBM allocation, DMA-BUF import where needed, synchronization and physical KMS presentation.
- Do not exclude a machine solely because of its release year.
- Do not promise support solely because Linux boots or a GLES library is installed.
- Avoid obsolete vendor drivers and unsupported kernel patches as permanent product dependencies.
- Keep optional features capability-gated; a missing optional extension must not prevent the baseline desktop from starting if a supported fallback exists.

## Rendering and adaptive quality

The baseline renderer must remain correct with GLES 2.0. GLES 3.x features and extensions are optional optimizations, not universal assumptions.

The compositor and shell should adapt optional work without compromising usability:

- Reduce or disable blur, shadows and expensive transitions on constrained hardware.
- Prefer short animations and provide reduced-motion behavior.
- Avoid unnecessary full-screen redraws and off-screen passes.
- Use bounded resource pools and avoid blocking the presentation loop.
- Adapt frame pacing and effects to measured rendering time.
- Keep text legible, focus visible, hit targets usable and accessibility behavior consistent.

DMA-BUF, format modifiers, direct scanout and explicit synchronization are optimizations subject to runtime capability checks. They must not be treated as universally available.

## Display profiles

- **Legacy validation:** one 1280×720 display at 60 Hz.
- **Low-end laptop reference:** one 1366×768 display at 60 Hz.
- **Standard profile:** one 1920×1080 or 1920×1200 display at 60 Hz.
- **Advanced profile:** higher resolutions, refresh rates above 60 Hz and multiple displays; each combination requires separate certification.

Resolution alone does not determine performance. CPU scheduling, GPU throughput, memory bandwidth, output timing and video-decode capability must also be measured.

## Driver and vendor policy

Fedora supplies the kernel drivers, firmware and Mesa stack selected for the current Live image. The image enables only official Fedora repositories; RPM Fusion and other third-party repositories are not configured. Any future vendor-driver source must be reviewed and explicitly approved before it becomes part of the image.

- **AMD:** use Fedora's supported kernel driver and Mesa EGL/GLES stack where available.
- **Intel:** use Fedora's supported kernel driver and Mesa EGL/GLES stack where available.
- **NVIDIA:** evaluate the exact supported driver, EGL implementation, GBM integration and DRM/KMS path. Do not assume compatibility from the vendor name.
- **Other devices:** evaluate the maintained driver and actual EGL/GLES capabilities.

AureaOS must not maintain a parallel driver catalog, install firmware by guessing vendor/model, or implement a replacement hardware-discovery system.

## Installer and runtime checks

Installer preflight is intentionally a coarse check. It may verify architecture, memory, storage and the presence of a DRM node, but it cannot certify graphics support.

The live compositor must perform the authoritative runtime checks:

1. Open the selected DRM device and establish the session.
2. Initialize GBM and the EGL display on the intended device.
3. Create a GLES 2.0 context and verify the operations required by the baseline renderer.
4. Query renderable formats and supported DMA-BUF import paths where used.
5. Create the legacy compositor backend DRM presenter and validate actual KMS submission/completion.
6. Report optional synchronization, modifiers, direct-scanout and higher GLES capabilities separately.
7. Reject unsupported graphics configurations clearly; do not select a second renderer.

The presence of `/dev/dri/card*` does not prove that EGL/GLES initialization or physical presentation will work. A successful off-screen render does not prove that a frame reaches a monitor.

## Certification matrix

The following are required validation targets, not claims of current support:

- [ ] Modern AMD hardware using the Fedora-supported Mesa EGL/GLES stack and physical DRM/KMS output.
- [ ] Modern Intel hardware using the Fedora-supported Mesa EGL/GLES stack and physical DRM/KMS output.
- [ ] Supported NVIDIA driver path with working EGL, GBM and DRM/KMS presentation.
- [ ] Older AMD hardware with a currently maintained kernel/Mesa driver.
- [ ] Older Intel hardware with a currently maintained kernel/Mesa driver.
- [ ] Older NVIDIA hardware with a currently maintained compatible driver, where available.
- [ ] GLES 2.0 baseline on physical hardware.
- [ ] GLES 3.x optional capabilities and format/modifier variations.
- [ ] 4 GiB and 8 GiB memory-pressure profiles.
- [ ] 720p legacy and 1366×768 low-end display profiles.
- [ ] Hotplug, session pause/resume and mixed-DPI multi-display behavior.
- [ ] Mouse, touchpad, touchscreen and tablet coexistence.

No vendor family or year range is certified until a representative physical system completes the relevant tests. The Lenovo development laptop is a useful compatibility target, not proof that every older system is supported.

## Related architecture

- [Desktop Platform Architecture](AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md)
- [Fedora Base](FEDORA-BASE.md)
- [Desktop Rendering and Media Pipeline](DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md)
