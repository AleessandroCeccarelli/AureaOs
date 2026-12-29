<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# GPU Platform Integration and Compatibility

- Status: architectural contract; implementation and hardware qualification are incremental.
- Platform baseline: Fedora Linux 45, x86_64, Wayland-only, EGL/OpenGL ES 2.
- Scope: GPU discovery observations, driver-stack readiness, graphics-device selection, and compatibility reporting.
- Authority: Linux/Fedora owns kernel drivers, firmware, udev and Mesa/platform graphics implementations. AureaOS owns graphics policy, service lifecycle, renderer integration and user-facing diagnostics.

## 1. Product requirement

A supported desktop GPU may be replaced while the computer is powered off. On the next boot, AureaOS must use the hardware and driver stack available on that installation without requiring the desktop compositor to be rewritten or the operating system to be reinstalled.

This requirement does not promise that every GPU is supported. Compatibility is determined by the complete kernel-driver, firmware, userspace EGL/GLES, GBM and DRM/KMS path, not by vendor name or PCI ID alone.

## 2. No AureaOS driver stack

AureaOS must not implement a parallel GPU driver manager, driver catalog, kernel-module loader, firmware installer or hardware-discovery system.

The platform foundation provides:
- PCI device enumeration and kernel driver binding;
- maintained kernel DRM drivers;
- firmware packages and firmware loading;
- udev device events and device-node metadata;
- Mesa and vendor-supported EGL/OpenGL ES implementations;
- GBM and DRM/KMS interfaces.

AureaOS consumes these facilities through narrow adapters. The project may define package composition and release compatibility policy, but it must not guess a firmware package from a product name or download/install a driver at runtime.

The Fedora image package set must include the supported kernel module and firmware packages selected by the distribution maintainers. Driver binding is performed by the kernel and platform mechanisms during boot. Any future proprietary vendor-driver source requires explicit repository, licensing, security, update and release-policy approval; it is not assumed to be available.

## 3. Service ownership

- **Linux/Fedora platform:** PCI enumeration, kernel driver binding, firmware, udev, DRM nodes and graphics userspace.
- **Aurea DRM:** canonical DRM device identity and typed observations of discovered DRM devices. It does not open descriptors or own renderer selection.
- **Aurea Session:** authorized acquisition and release of DRM device descriptors.
- **Aurea Graphics:** GBM/EGL integration, graphics-device initialization, renderer resource ownership, and capability reporting for the selected graphics path. Mesa remains the graphics API implementation.
- **Aurea Display/KMS:** connector/CRTC/plane inventory, output topology, modeset, scanout and presentation lifecycle.
- **Aurea Compositor:** scene composition and frame scheduling. It consumes an initialized graphics/presentation contract and does not inspect PCI vendor IDs or select kernel drivers.
- **Aurea Shell/Settings:** user-facing status and diagnostics from service contracts; it does not make low-level driver decisions.

These responsibilities do not require a new always-running daemon or a universal event bus. Services may remain in-process where that is the simplest correct ownership model.

## 4. Boot and device-admission sequence

1. Firmware and the Linux kernel enumerate the installed hardware.
2. The kernel binds an available supported DRM driver; platform firmware facilities provide required firmware.
3. udev publishes DRM device availability and metadata.
4. Aurea DRM records the discovered device identity and node metadata. Runtime node names such as `card0` are not persistent hardware identities.
5. Aurea Session authorizes opening the selected device. The opened descriptor is checked against the discovered identity; a discovery path alone is not trusted as proof of the opened device.
6. Aurea Graphics initializes GBM and EGL against the admitted device and checks the baseline GLES 2.0 requirements.
7. Aurea Display/KMS discovers usable connectors, modes and presentation resources.
8. The desktop publishes readiness only when the required renderer and physical presentation path are initialized.

A DRM node existing is not sufficient evidence of graphics readiness. EGL initialization, GLES capabilities, GBM allocation and actual DRM/KMS presentation are separate gates.

## 5. Device selection and multiple GPUs

The first supported path must choose a device based on observed capabilities and the output/presentation relationship, not on a hard-coded vendor preference or persistent `cardN` number.

For a machine with multiple GPUs:
- enumerate each DRM device independently;
- preserve canonical identity and per-device capability results;
- associate connectors and outputs with the device that actually exposes them;
- select a renderer device only when its EGL/GLES and buffer-sharing relationship with the presentation device is supported;
- do not assume that a render node and a primary node can be paired merely because they share a vendor or model name.

Cross-GPU rendering, DMA-BUF import, modifier negotiation, explicit synchronization, PRIME offload and dynamic workload migration are optional advanced capabilities. They must be negotiated and implemented explicitly; they are not prerequisites for the initial single-GPU desktop.

## 6. Capability report and failure behavior

Aurea Graphics should publish a bounded, typed capability report containing only observed facts, such as:
- canonical DRM device identity and current node association;
- initialized EGL display/context status;
- GLES version and required baseline operations;
- supported buffer formats and any explicitly queried modifiers;
- GBM allocation readiness;
- supported import/export and synchronization capabilities;
- the exact failed initialization stage and a sanitized diagnostic.

Do not infer capabilities from vendor/model strings. Do not silently downgrade to a software renderer: Roma 1.0 has no planned software-renderer fallback. If the required EGL/GLES2 + DRM/KMS path is unavailable, the desktop must report the missing capability and fail visibly.

Diagnostics must distinguish at least: no DRM device, no usable kernel driver, firmware/driver initialization failure reported by the platform, no usable EGL display, GLES 2.0 baseline unavailable, GBM allocation failure, and no usable KMS output/presentation route.

## 7. Offline GPU replacement

When a user powers the machine off and replaces an AMD GPU with an Intel or NVIDIA GPU:
- no old runtime descriptor, GBM object, EGL context, renderer or KMS object survives the shutdown;
- on the next boot, the kernel and platform stack enumerate and bind the new device;
- AureaOS discovers the new DRM identity and performs the normal admission and graphics initialization sequence;
- old runtime device IDs and connector IDs are not reused as persistent identities;
- the new GPU is supported only if its exact installed driver/userspace stack passes the baseline capability gates.

A GPU replacement does not itself require an AureaOS code or compositor change. It may require a supported Fedora package/firmware set, and NVIDIA support remains conditional on an approved and working driver/EGL/GBM/DRM/KMS distribution path.

## 8. Implementation stages

1. Keep the existing Aurea DRM inventory metadata-only and align its discovery events with the udev/platform source.
2. Define a small Aurea Graphics capability and initialization contract around the existing GBM/EGL implementation; do not create a second allocator or driver registry.
3. Connect admitted DRM identity, Session descriptor, GBM/EGL initialization and KMS presentation without leaking raw platform handles into public APIs.
4. Add explicit diagnostics and readiness gating for each required stage.
5. Add multi-GPU enumeration and deterministic device/output association.
6. Implement cross-GPU rendering/offload only where a real supported hardware configuration and consumer require it.
7. Qualify AMD, Intel and NVIDIA configurations independently against the hardware compatibility matrix.

No stage is complete merely because its types or documentation exist. Build, runtime and physical-hardware evidence must be recorded separately when the project reaches its planned integrated verification phase.

## 9. Non-goals

- Reimplementing AMD, Intel or NVIDIA kernel drivers.
- A proprietary AureaOS driver installer or firmware downloader.
- Guessing support from PCI IDs or marketing names.
- Persisting `/dev/dri/cardN`, connector IDs or other boot-local identifiers.
- A software-renderer fallback for Roma 1.0.
- Requiring multi-GPU offload for the first visible desktop.
- Adding hot-removal of an internal PCIe GPU as a normal desktop lifecycle requirement.

## Related architecture

- [AURORA Platform Adapters](04-PLATFORM-ADAPTERS.md)
- [Display DRM/KMS Resource Ownership](29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)
- [Hardware Requirements and Compatibility Policy](../HARDWARE-REQUIREMENTS.md)
- [Desktop Platform Architecture](../AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md)
