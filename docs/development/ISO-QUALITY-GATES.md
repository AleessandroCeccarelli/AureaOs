# AureaOS ISO quality gates

## Purpose

A green Rust CI run is source-level evidence. It is not a boot test of the Fedora Live image. The ISO factory therefore has a separate validation chain that tests the generated artifact, not only the source tree.

KIWI NG remains the image builder. Fedora's RPM, systemd and ELF inspection tools validate the target root filesystem. openQA's os-autoinst engine drives a UEFI QEMU virtual machine to exercise the generated Live ISO.

## Validation stages

1. **KIWI prepare/create** — resolve and install the Fedora 45 image packages, run the AureaOS image hook, and produce the UEFI Live ISO.
2. **ISO structure** — inspect the El Torito EFI boot image, EFI/BOOT/BOOTX64.EFI, KIWI earlyboot and GRUB configuration, kernel/initramfs payload, ISO volume ID and LiveOS SquashFS.
3. **Complete root filesystem** — extract the complete SquashFS, query and verify its RPM database, save a sorted RPM inventory, and require the Fedora boot, logind and DRM/GBM/EGL/GLES runtime packages.
4. **ELF dependency closure** — run `lddtree` against the extracted image root, so the compositor's interpreter and shared libraries are resolved from the image rather than the build host.
5. **systemd unit verification** — run `systemd-analyze verify` against the extracted image root for the AureaOS desktop session, recovery getty and NetworkManager units.
6. **UEFI boot and session smoke test** — the native ISO build automatically runs os-autoinst's QEMU backend with OVMF UEFI and a virtio-vga device, using TCG rather than requiring host KVM.

The root filesystem reports are written under the KIWI result directory's `validation/` folder. openQA screenshots, serial output and test results are retained in the same result directory under `openqa/`. They include the RPM database result, full RPM inventory, required package query, compositor ELF dependency tree and systemd unit verification output.

## Local Fedora 45 use

Install the validation and virtual-machine tools:

```bash
sudo dnf install xorriso squashfs-tools mtools dracut rpm pax-utils systemd \
  os-autoinst qemu-system-x86-core qemu-img edk2-ovmf
```

Build the ISO natively from the clean `main` checkout as usual:

```bash
cd ~/AureaOs
git switch main
git pull --ff-only origin main
bash tools/iso/build-live-iso.sh
```

The build automatically runs the openQA/os-autoinst smoke test against the exact candidate ISO before publishing it. To repeat that test independently against an existing image, run:

```bash
bash tools/iso/tests/run-openqa-smoke.sh ~/Documenti/AureaOS.iso
```

The test work directory is preserved under `/var/tmp/aureaos-openqa-<timestamp>` by default. Set `AUREAOS_OPENQA_WORKDIR` to choose another absolute path. Screenshots, serial output and test results are retained there for diagnosis.

## What the openQA smoke test does

- Boots the actual ISO through OVMF UEFI and the ISO's GRUB2 bootloader.
- Temporarily appends a serial console and systemd console logging to the selected GRUB kernel line inside the VM. The release ISO itself is not modified.
- Waits for systemd to report that the AureaOS Native Desktop Session has started.
- Keeps the VM running beyond the session launcher's 60-second DRM wait window and fails if systemd reports that the desktop service exits or fails.
- Saves the virtual display screenshot and checks that the display settles.

The first openQA pass is a boot/session smoke test. It does not yet contain pixel needles for the wallpaper, Dock, Launcher or context menu. The screenshot is preserved so that a known-good reference can be established from a real VM frame before adding image-matching assertions. A stable screen alone is not proof of the expected desktop artwork.

## Acceptance boundaries

- A successful rootfs audit proves package inventory, selected runtime package presence, the compositor's ELF dependency resolution and the selected systemd unit definitions.
- A successful openQA run proves that the ISO boots under the tested UEFI/QEMU virtual hardware profile and that the graphical session service remains alive through the DRM startup window.
- Neither result replaces the direct UEFI USB boot on the target Lenovo. The physical acceptance test must still verify the actual display, wallpaper, moving pointer, Dock, Launcher and right-click menu on that machine.

The ISO workflow remains manually dispatched because image construction and VM boot testing are deliberately separate from the fast Rust CI on every source change. It is a diagnostic/release gate, not the native ISO delivery destination: the user's final ISO remains in `~/Documenti`.
