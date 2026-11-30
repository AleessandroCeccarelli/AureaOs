<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Roma 1.0 — Hardware Requirements and Compatibility Policy

## Purpose

AureaOS aims to support a broad range of x86-64 computers, from systems approximately fifteen years old to current hardware. This is a product compatibility goal, not a promise that every machine from that period has a supported accelerated GPU.

Support is decided by the complete platform capability: Fedora kernel and firmware, CPU, RAM, maintained graphics driver, OpenGL ES/EGL implementation and features, DRM/KMS presentation, display and input devices. A GPU name or the presence of the Vulkan loader alone is not proof of support.

The product must remain Wayland-only with GLES2/EGL acceleration and planned Pixman fallback. It will not add X11, XWayland, Vulkan dependencies or X11/XWayland compatibility paths to make unsupported hardware appear supported.

## Platform baseline

- **Distribution:** Fedora Linux 45, x86_64 for Roma 1.0.
- **CPU architecture:** x86-64. Do not impose x86-64-v3 as a blanket requirement for the fifteen-year compatibility goal. Any higher instruction-set requirement must be justified by a specific dependency and checked by the installer.
- **Memory target:** 8 GiB is the practical target for a complete desktop and ordinary applications. A reduced session on 4 GiB may be investigated for legacy systems, but is not certified until boot, compositor, memory pressure and common workflows are measured.
- **Firmware and kernel:** use the Fedora-supported kernel and firmware packages. AureaOS does not ship its own kernel driver stack.
- **Display:** at least one usable DRM/KMS output through a Fedora-supported kernel driver.
- **Session access:** use Fedora's logind/libseat integration.
- **Graphics API:** a usable Vulkan implementation, hardware accelerated where the installed GPU driver supports it, otherwise an approved software Vulkan implementation if performance is acceptable.

These values distinguish design targets from verified certification. Do not describe a configuration as supported until the exact system has passed physical validation.

## Four compatibility classes

| Class | Platform capability | AureaOS behavior | Support statement |
|---|---|---|---|
| Modern hardware Vulkan | Maintained GPU driver exposes the Vulkan features required by the modern renderer and a working presentation path | Full native renderer; optional effects enabled according to measured performance | Primary certification target |
| Legacy hardware Vulkan | Maintained driver exposes Vulkan but lacks one or more modern renderer features | Use a separate legacy Vulkan render-pass/synchronization path only after the complete pipeline is implemented and validated | Compatibility target; not yet certified by family name |
| Software Vulkan | No usable hardware Vulkan path, but Mesa lavapipe or another approved software Vulkan implementation is available | Same Vulkan API; reduce effects, resolution and frame workload according to measured performance | Best-effort legacy target; no performance guarantee |
| Unsupported | No usable Vulkan implementation, no supported Wayland/DRM/KMS presentation path, or resources are insufficient for a usable session | Explain the specific missing capability; do not switch to OpenGL or X11 | Not supported |

The software path is not a hidden OpenGL fallback. Lavapipe is a Vulkan implementation running on the CPU. It can provide a compatibility route on some older machines, but a weak CPU, limited RAM or slow memory may make the result impractical.

## Fifteen-year hardware objective

The project will actively investigate computers from approximately 2011 onward. The age of a computer is not itself the acceptance test.

Some older AMD GCN GPUs can expose Vulkan through RADV, subject to the kernel driver generation and current kernel support. Other older integrated GPUs and legacy NVIDIA devices may lack a maintained Vulkan driver compatible with the current Fedora release. Driver maintenance and Vulkan feature support can be more restrictive than the physical age of the computer.

Consequently:

- Do not exclude an older computer solely because of its release year.
- Do not promise support solely because Linux boots on it.
- Check the active kernel driver, Vulkan device, required features, DRM/KMS output and actual frame presentation.
- Prefer a legacy Vulkan renderer over raising the minimum Vulkan feature set unnecessarily, provided the implementation remains maintainable and secure.
- Use software Vulkan only where measured performance is adequate for the intended reduced desktop.
- Do not carry obsolete vendor drivers or unsupported kernel patches as a permanent product dependency.

## Rendering requirements and adaptive quality

The modern renderer may use Vulkan 1.3 features such as Dynamic Rendering and Synchronization 2. These features are not automatically available on every older Vulkan device.

A separate legacy renderer may use Vulkan render passes and the synchronization features available on older supported implementations. It must cover the complete desktop scene: wallpaper/background, windows, client surfaces, cursor, UI, clipping, alpha composition, resource lifetime and output presentation. A helper function or an enum value does not constitute a working compatibility renderer.

DMA-BUF, DRM format modifiers, direct scanout, foreign queue-family ownership and explicit synchronization are optional optimizations. They must not be mandatory when a simpler supported Vulkan presentation route is available.

The compositor and shell must adapt optional work without compromising usability:

- Reduce or disable blur, shadows and expensive transitions on constrained hardware.
- Prefer short, simple animations and allow reduced-motion settings.
- Avoid unnecessary full-screen redraws and off-screen passes.
- Use bounded resource pools and avoid blocking the presentation loop.
- Adapt frame pacing and effects to measured rendering time.
- Keep text legible, focus visible, hit targets usable and accessibility behavior consistent.

The UI adapts to the logical size and scale information reported by the platform. AureaOS does not need to know the internal panel technology or vendor implementation.

## Display profiles

- **Legacy validation:** one 1280×720 display at 60 Hz.
- **Low-end laptop reference:** one 1366×768 display at 60 Hz.
- **Standard profile:** one 1920×1080 or 1920×1200 display at 60 Hz.
- **Advanced profile:** higher resolutions, refresh rates above 60 Hz and multiple displays; each combination requires separate certification.

Resolution is only one part of performance. CPU scheduling, GPU throughput, memory bandwidth, output timing and video decode capabilities must also be measured.

## Driver and vendor policy

Fedora supplies kernel drivers, firmware, Mesa and the Vulkan loader. RPM Fusion Free and Nonfree are enabled in the AureaOS image to make additional packages available.

- AMD: use Fedora's kernel driver and Mesa RADV where supported.
- Intel: use Fedora's kernel driver and Mesa ANV where supported.
- NVIDIA: use a supported Fedora/RPM Fusion driver package when required and compatible with the exact GPU and kernel. Proprietary driver packages are hardware-specific and are not installed indiscriminately.
- Other devices: evaluate the maintained Fedora driver and Vulkan implementation on its actual capabilities.

AureaOS must not maintain a parallel driver catalog, install firmware by guessing vendor/model, or implement a replacement hardware discovery system.

## Installer and runtime checks

Installer preflight should report capability results rather than use a rigid marketing-model whitelist. The current `tools/installer/check-hardware-requirements.sh` still enforces the previous x86-64-v3, 8-GiB and hardware-Vulkan-1.3 gates; that script is not yet aligned with this policy and must be revised before it is used to accept/reject the new hardware target.

The intended preflight checks are:

1. CPU architecture and any actually required instruction-set features.
2. Available RAM and storage.
3. Active DRM device and kernel driver.
4. Vulkan physical devices and driver identity.
5. Required Vulkan API version and individual feature support for each available renderer path.
6. Whether the selected output can be presented through the supported Smithay/Linux backend.
7. Whether software Vulkan is available when hardware Vulkan is insufficient.

A Vulkan loader being installed does not mean a Vulkan device exists. A Vulkan device existing does not mean it supports the renderer. A renderer being able to create an offscreen image does not prove that it can present to a physical display.

## Certification matrix

The following are required validation targets, not claims of current support:

- [ ] Modern AMD hardware using RADV and physical DRM/KMS output.
- [ ] Modern Intel hardware using ANV and physical DRM/KMS output.
- [ ] Supported NVIDIA proprietary driver path.
- [ ] Older AMD GCN hardware with the Fedora kernel driver and RADV, where available.
- [ ] Older Intel hardware with the actually available Vulkan driver/features.
- [ ] Older NVIDIA hardware with a currently maintained compatible driver, where available.
- [ ] Legacy Vulkan renderer on physical hardware.
- [ ] Lavapipe software Vulkan on a low-resource CPU.
- [ ] 4 GiB and 8 GiB memory-pressure profiles.
- [ ] 720p legacy and 1366×768 low-end display profiles.
- [ ] Hotplug and mixed-DPI multi-display behavior.
- [ ] Mouse, touchpad, touchscreen and tablet coexistence.

No vendor family or year range is certified until a representative physical system completes the relevant tests. The existing Lenovo development laptop is a useful compatibility target, not proof that every older system is supported.

## Related architecture

- [Desktop Platform Architecture](AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md)
- [Fedora Base](FEDORA-BASE.md)
- [Vulkan Device Foundation](VULKAN-DEVICE-FOUNDATION.md)
- [Vulkan / DRM Scanout Status](VULKAN-SCANOUT-STATUS.md)
