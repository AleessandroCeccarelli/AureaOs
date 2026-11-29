# AureaOS ISO build strategy

Date: 2026-11-29
Status: Fedora 45 + KIWI NG implementation committed; first end-to-end build pending.

## Decision

Fedora Linux 45 is the system base for AureaOS Roma 1.0. KIWI NG is the sole image factory for the initial release. The image is a hybrid Live ISO using GRUB2, dracut's KIWI Live module and a SquashFS root.

This is a product-layer decision: Fedora provides the kernel, firmware, package ecosystem and system services; AureaOS owns the desktop, session, visual identity and first-party applications. No GNOME, KDE or Xfce desktop is installed.

## Research basis

The selected implementation follows KIWI NG's documented Live ISO type and build phases:
- `flags="overlay"` selects KIWI NG's `kiwi-live` dracut module.
- `filesystem="squashfs"` creates the compressed read-only Live root.
- `UEFI firmware target="true"` requests the UEFI boot image for BIOS/UEFI media.
- GRUB2 is selected through KIWI's bootloader schema.
- KIWI `system prepare` creates the root tree; `system create` produces the image.
- Fedora 45 publishes the KIWI CLI and KIWI Live dracut module in its official repositories.

References:
- https://osinside.github.io/kiwi/example_use_cases/build_live_iso.html
- https://osinside.github.io/kiwi/building_images/build_process.html
- https://osinside.github.io/kiwi/commands/system_prepare.html
- https://osinside.github.io/kiwi/commands/system_create.html
- https://osinside.github.io/kiwi/image_description/elements.html
- https://packages.fedoraproject.org/pkgs/kiwi/kiwi-cli/fedora-45.html
- https://packages.fedoraproject.org/pkgs/kiwi/dracut-kiwi-live/fedora-45.html

KIWI NG's current supported build-host matrix lists Fedora Linux 43 and newer. Fedora 45 is therefore within the documented host range.

## Repository implementation

- `tools/iso/fedora/config.xml`: Fedora 45 repositories, signed RPM policy, package selection, KIWI Live SquashFS type and GRUB2.
- `tools/iso/fedora/config.sh`: native desktop compilation, asset generation, PAM/systemd session setup, runtime dependency checks and removal of build-only inputs.
- `tools/build/bootstrap-fedora.sh`: KIWI prepare phase.
- `tools/iso/build-live-iso.sh`: immutable source snapshot, build workspace, prepare/create orchestration, resume guard, structural validation and artifact publication.
- `tools/iso/tests/validate-live-image.sh`: El Torito, UEFI boot image, Live SquashFS and AureaOS payload checks.
- `tools/iso/INTERNAL-ASSISTANT-HANDOFF.md`: current operating contract.

## Bootloader and Live root

KIWI NG owns the GRUB2 BIOS/UEFI boot layout and ISO mastering. dracut with the KIWI Live module locates the Live medium and mounts the SquashFS root with an overlay. AureaOS does not assemble a custom UKI, EFI image or El Torito catalog.

Secure Boot is disabled for the initial Roma 1.0 validation target. Its signing/enrollment design is separate.

## Build and recovery

Run:

```bash
bash tools/iso/build-live-iso.sh
```

The script requires a clean committed checkout and snapshots the exact commit. If prepare completed but create failed, retry with the same workspace and:

```bash
RESUME=1 bash tools/iso/build-live-iso.sh
```

A failed prepare requires a new `BUILD_ROOT`. Failed workspaces, logs and candidate artifacts are preserved.

## Validation gates

1. Fedora package resolution and KIWI prepare completion.
2. KIWI create completion and ISO structural validation.
3. QEMU/OVMF UEFI boot, plus Legacy BIOS boot is not a Roma 1.0 target.
4. Physical Ventoy boot on the target Lenovo.
5. AureaOS desktop visibility and hardware validation (pointer, input, DRM/KMS, Vulkan, network and audio).

The implementation is committed, but no build, QEMU boot or physical boot is claimed successful until the actual run output is recorded.
