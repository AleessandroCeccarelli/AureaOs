# AureaOS Roma 1.0 — Pragmatic Platform Decisions

Date: 2026-11-29  
Status: selected defaults for the first bootable Live ISO

This record deliberately favors mature, documented integration over purity constraints that increase delivery risk without providing a product benefit.

## 1. Distribution and image factory

- Base: Fedora Linux 45 x86_64 for Roma 1.0.
- Image factory: KIWI NG using Fedora's packaged KIWI and dracut integration.
- Live filesystem: SquashFS plus KIWI's supported overlay path.
- Initramfs: dracut with `dracut-kiwi-live`.
- Build host: Fedora 44 or 45 is acceptable for development if the Fedora KIWI package requirements are met; Fedora 45 is preferred to match the target.
- No custom initramfs, hand-built UKI, EFI image sizing, or manually assembled El Torito catalog.

Fedora 45 is a current release as of this decision. Fedora 44 is also supported; the build target and host do not have to be identical, but matching them reduces variables.

## 2. Bootloader: GRUB2

**Decision: keep GRUB2 for the first release.**

Reasons:
- KIWI NG supports GRUB2 as a first-class bootloader for Live ISO images.
- KIWI documents GRUB2 Live ISO output and hybrid media behavior.
- GRUB2 has broad firmware and filesystem support, mature menu/configuration behavior, and established distribution integration.
- The previous custom systemd-boot/UKI route introduced avoidable work around EFI image sizing, UKI section extraction, initramfs inspection and ISO mastering.

systemd-boot is not inherently bad. It is smaller and simpler for a controlled UEFI-only setup, but KIWI documents important constraints: boot files are read from the EFI System Partition, whose default 20 MB size is usually too small, and the ESP size/bootctl integration must be adjusted. It does not provide a benefit that justifies changing bootloader again while the first ISO is not yet working.

Initial target: x86_64 UEFI. Legacy BIOS can be added later if a real supported hardware requirement justifies the extra matrix. Secure Boot is a separate gate; do not claim it works until the signed chain is tested.

## 3. Wayland and XWayland

**Decision: keep Wayland as the native desktop protocol; permit XWayland as an optional compatibility service.**

Wayland-only should mean that AureaOS does not run an Xorg desktop or use X11 as its native compositor/session architecture. It does not need to mean that the system is forbidden from running legacy X11 applications.

XWayland is an X server that runs X clients under a Wayland compositor. It is a compatibility layer, not a replacement for the Wayland compositor. Smithay exposes optional XWayland integration behind its `xwayland` feature. Do not force XWayland into the minimal first ISO until the native session is stable; add it as an optional compatibility package and test path afterward.

The build host's desktop environment (Xfce, GNOME, KDE or none) does not determine the desktop environment inside the KIWI target image. KIWI builds the target root from its own package description. Xfce on the developer laptop is not a blocker and does not need to be removed to build AureaOS.

## 4. Smithay and graphics APIs

**Decision: retain Smithay 0.7 and keep the existing AureaOS Vulkan renderer, but remove Vulkan 1.3 as an unconditional hardware requirement for every device.**

Smithay provides Wayland protocol handling, DRM/KMS, GBM, libinput, libseat, device discovery and rendering abstractions. Its `backend_vulkan` feature exposes Vulkan backend/device functionality through `ash`; it does not provide a ready-made Vulkan compositor renderer. Smithay's documented renderer implementations are GLES2, glow integration and Pixman.

AureaOS is not starting from zero here: the repository already contains a substantial project-owned Vulkan renderer and DRM/KMS scanout path (`components/aurea-compositor/src/vulkan/` and `components/aurea-compositor/src/drm/scanout_renderer.rs`). It includes resource allocation, shaders, SHM texture upload/composition, DMA-BUF handling and scanout lifecycle code. The critical distinction is that this is our own implementation, not a renderer supplied by Smithay, and it still needs physical-hardware validation.

For Roma 1.0:
- Keep Smithay for Wayland protocol, DRM/KMS, GBM, libinput, libseat and compositor integration.
- Keep the AureaOS Vulkan renderer as the preferred path when the GPU/driver exposes all required capabilities and passes runtime allocation/import/presentation checks.
- Do not reject the whole machine or fail the desktop merely because Vulkan 1.3, a DMA-BUF extension, or a particular scanout modifier is unavailable. Add a tested GLES2/EGL fallback using Smithay's supported renderer path for compatible hardware.
- Keep Pixman as a software/debug fallback where the architecture supports it; do not confuse it with accelerated performance.
- Keep Vulkan loader/drivers and continue improving the custom renderer, but gate advanced features on runtime capability checks rather than assuming all GPUs support them.

This preserves the Vulkan investment while preventing a single GPU capability from becoming an avoidable installation/boot blocker. The fallback is an engineering task that must be implemented and tested; it must not be claimed to exist until it does.

## 5. GNOME, Xfce and the developer laptop

The developer desktop is not part of the target image. GNOME Workstation is a convenient, well-tested Wayland development environment, but it is not mandatory for building a KIWI image. Xfce is also acceptable as a host desktop; it neither prevents KIWI from creating an image nor determines AureaOS's compositor behavior.

Do not reinstall the laptop merely to replace Xfce. First identify the installed Fedora release and disk/RAM state. Fedora 44 is supported and can build the Fedora 45 target. Prefer a normal supported upgrade to Fedora 45 only if the host is Fedora 44 and the user wants to align the machine; a clean reinstall is unnecessary for the ISO build.

With 8 GB RAM and a dual-core AMD A9:
- Build with one Cargo job and no incremental compilation.
- Avoid running a VM for the initial boot check.
- Use the physical Lenovo and Ventoy for the first boot.
- Keep the build root and Cargo cache on disk; monitor free space.
- Close browsers and other heavy applications during the build.
- Prefer the GitHub build runner for repeatable package/root-tree work if local memory pressure becomes a problem; use the laptop for the final physical boot test.

## 6. First ISO acceptance path

1. Verify host release, free disk, memory and existing container inventory.
2. Keep the host installation unless it is unsupported or broken.
3. Install only Fedora KIWI host prerequisites; do not install GNOME just to build.
4. Resolve every Fedora package name against Fedora 45 repositories before KIWI prepare.
5. Run KIWI prepare and create with logs preserved.
6. Run structural validation and checksum.
7. Write the exact ISO to Ventoy and boot the Lenovo in UEFI mode.
8. Verify that the native AureaOS session becomes visible.
9. Only then proceed to input, multi-monitor, DRM/KMS, GLES and Vulkan hardware work.

QEMU/OVMF is useful but optional for this hardware-constrained development machine. A physical boot test is an acceptable first acceptance gate, provided the ISO checksum and exact build commit are recorded.

## 7. Current known package-resolution defect

A GitHub Actions build on 2026-11-29 failed before KIWI prepare because the Fedora image profile requested nonexistent package names `wayland-libs-client` and `wayland-libs-server`. Fedora 45 publishes `libwayland-client` and `libwayland-server`; the profile has been corrected to those names in commit `13dabb97ab584395c9ef0e061e88f37c55f37f6a`.

The next workflow run must prove package resolution proceeds. This correction is not evidence that KIWI prepare or ISO creation has succeeded.

## References

- Fedora 45 release: https://fedoramagazine.org/announcing-fedora-linux-45/
- Fedora Workstation 45: https://fedoraproject.org/workstation/download/
- KIWI GRUB2 Live ISO documentation: https://osinside.github.io/kiwi/example_use_cases/iso_to_usb_stick_grub2_boot_from_iso.html
- KIWI bootloader schema and systemd-boot ESP constraints: https://osinside.github.io/kiwi/image_description/elements.html
- KIWI Live dracut boot parameters: https://osinside.github.io/kiwi/building_images/boot_process.html
- Smithay 0.7 features: https://docs.rs/crate/smithay/0.7.0/features
- Smithay 0.7 renderer API: https://smithay.github.io/smithay/smithay/backend/renderer/index.html
- Smithay 0.7 GLES renderer: https://smithay.github.io/smithay/smithay/backend/renderer/gles/index.html
- Fedora 45 XWayland package: https://packages.fedoraproject.org/pkgs/xorg-x11-server-Xwayland/xorg-x11-server-Xwayland/
- Fedora 45 Wayland development package: https://packages.fedoraproject.org/pkgs/wayland/wayland-devel/fedora-45.html

## Fedora 45 compatibility details

The first KIWI prepare attempt exposed two concrete Fedora package-manager mismatches:

- Fedora 45 provides Wayland runtime packages as `libwayland-client` and `libwayland-server`; the image definition now uses those names.
- KIWI NG's DNF5 backend currently appends `--disable-plugin=priorities,versionlock`. Those legacy plugin names are not present in Fedora 45 DNF5 (versionlock is a built-in command), and DNF5 returns a non-zero result for unmatched plugin names. `tools/iso/kiwi-compat/sitecustomize.py` applies a process-local compatibility shim that removes only this obsolete argument. It does not modify the installed KIWI package and becomes a no-op if upstream removes the argument.

Fedora repository metadata signatures are not enabled for the Fedora metalink endpoints used by this image; RPM package signature verification remains enabled. The first failed attempt also showed that `repository_gpgcheck=true` caused a 404 for `repomd.xml.asc`; this setting has been removed while `package_gpgcheck=true` and Fedora RPM key verification remain active.
