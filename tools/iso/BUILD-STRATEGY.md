# AureaOS Live ISO build strategy

Date: 2026-11-29
Status: selected for the next implementation phase; not yet built or hardware-tested.

## Decision

Replace the custom Debian Live + hand-assembled systemd-boot/UKI ISO pipeline with **KIWI NG building a Fedora-based Live ISO**.

Fedora 45 is the initial target userspace. Fedora is also the user's development host, but the build description must remain reproducible and independent of host-installed packages. The image factory will use KIWI NG's native image description, package resolution, root-tree configuration hooks, dracut Live boot support, and ISO creation.

This is a deliberate change of direction. The existing Debian factory and its workspaces are retained as historical/recovery material until the new path has produced and booted a replacement ISO. Do not keep extending the old Debian/UKI pipeline in parallel.

## Why KIWI NG + Fedora

- KIWI NG documents a first-class ISO hybrid Live image type. Its Live boot path uses the kiwi-live dracut module (flags=overlay) or the dracut dmsquash-live module (flags=dmsquash), instead of AureaOS assembling its own UKI and ESP.
- KIWI NG documents a direct kiwi-ng system build --description ... --target-dir ... workflow and QEMU testing of the resulting ISO.
- KIWI NG's current supported build hosts include Fedora Linux 40+, and Fedora's current image-definition work has also adopted KIWI.
- Fedora 45 has an official Live Workstation image and maintained package repositories.
- This removes custom UKI extraction/packing, custom ESP sizing, manual xorriso El Torito/GPT assembly, and Debian live-boot/findiso discovery logic from the critical path.

References:
- https://osinside.github.io/kiwi/example_use_cases/build_live_iso.html
- https://osinside.github.io/kiwi/commands/system_build.html
- https://documentation.suse.com/en-us/appliance/kiwi-9/single-html/kiwi/index.html
- https://fedoraproject.org/workstation/download/
- https://fedoraproject.org/wiki/Design_Suite/Fedora_45

## Implementation sequence

1. Create a minimal Fedora 45 KIWI Live profile with only boot-critical packages and the standard dracut Live path. Do not include AureaOS desktop code yet.
2. Build the ISO with KIWI NG and boot it in QEMU/OVMF (UEFI) and SeaBIOS (BIOS) where supported by the selected profile. Verify that the Live root is found and a shell/login is reached.
3. Test the same untouched ISO through the user's existing Ventoy workflow. Do not format the USB or add custom Ventoy integration.
4. Only after the minimal image boots, add AureaOS runtime, kernel/firmware, Vulkan/DRM/input dependencies and the systemd session service.
5. Build the AureaOS Rust desktop into the target root tree using a dedicated KIWI hook. Keep build-only Rust toolchain/cache outside the final image where possible.
6. Add validation for package presence, service enablement, image checksum and boot artifacts. Prefer KIWI's generated boot layout; do not create a custom UKI/ESP/xorriso stage unless a demonstrated requirement forces it.
7. Retire the old Debian scripts only after Fedora/KIWI passes QEMU and physical Ventoy tests.

## Guardrails

- Keep Rust, Wayland-only, Vulkan-only and Smithay; no X11/XWayland/OpenGL, GNOME/KDE/XFCE dependencies.
- Do not rewrite desktop code merely to match the new image factory.
- Do not convert the existing Debian live-build workspace into a Fedora root tree. Preserve it for diagnostics; the new profile starts clean.
- Do not claim the ISO works because KIWI exits successfully. Require QEMU boot and the user's Ventoy hardware test.
- Do not use findiso, Debian live-boot, manual UKI assembly, or custom EFI partition sizing in the new path.
- First milestone is a small, plain Fedora Live ISO. Validate the factory and boot chain before integrating AureaOS.

## Current status

Research and architecture decision only. No KIWI profile, Fedora root tree, ISO build, QEMU boot, or Ventoy test has yet been performed.