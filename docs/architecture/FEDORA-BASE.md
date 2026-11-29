<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Fedora Base

## Purpose

Fedora Linux 45 is the system foundation selected for AureaOS Roma 1.0. Fedora supplies the kernel, firmware, system services, device infrastructure, package ecosystem and security updates. AureaOS owns the desktop experience, system integration, visual identity and first-party applications.

The base distribution is an implementation detail of the product. The AureaOS desktop remains independent of GNOME, KDE, Xfce and other desktop environments.

## Target

- Distribution: Fedora Linux 45 Stable.
- Architecture: x86_64.
- Package manager: DNF5.
- Image builder: KIWI NG.
- Live initramfs: dracut with the KIWI NG Live module.
- Live root filesystem: SquashFS with the KIWI overlay path.
- Bootloader: GRUB2, generated and installed by KIWI NG.
- ISO layout: hybrid BIOS/UEFI with GPT/MBR compatibility requested from KIWI NG.
- Secure Boot: disabled for the initial Roma 1.0 validation image.
- Default installed filesystem target: Btrfs; the Live ISO filesystem choice does not define the eventual installed-disk layout.

## Image source of truth

The machine-readable image definition lives in `tools/iso/fedora/config.xml`. The associated `config.sh` hook configures the root tree and compiles the current AureaOS Rust desktop from the immutable source snapshot staged by the build coordinator.

The image definition owns:

- Fedora 45 base and updates repositories, using Fedora metalinks.
- Fedora package-signature and repository-signature verification.
- Runtime and build-time package selection.
- KIWI Live image type and dracut Live integration.
- GRUB2 bootloader selection and hybrid ISO layout.
- Italian locale, keyboard and timezone defaults.

The `root/` overlay is generated in the isolated build workspace. It contains the exact Git source snapshot used for that image; it is not maintained as a second editable copy in the repository.

## Build workflow

The supported entry point is:

```bash
bash tools/iso/build-live-iso.sh
```

The coordinator:

1. Requires a clean Git working tree and records the exact source commit.
2. Creates an immutable source snapshot using `git archive`.
3. Copies the Fedora KIWI description into a commit-specific workspace.
4. Stages the repository snapshot into the KIWI root overlay.
5. Calls `tools/build/bootstrap-fedora.sh`, which runs KIWI's `system prepare` phase.
6. KIWI installs the Fedora packages, applies the overlay and runs `config.sh`.
7. The hook builds `aurea-desktop`, generates approved cursor and context-menu assets, installs the session/PAM integration and removes build-only sources and tools.
8. KIWI's `system create` phase produces the Live ISO.
9. The validator checks the BIOS and UEFI El Torito entries, hybrid GPT map, Live SquashFS and AureaOS desktop payload.
10. The coordinator publishes a uniquely named ISO, SHA-256 sidecar, JSON manifest and the stable `AureaOS.iso` alias.

Host prerequisites are installed through Fedora DNF when KIWI is not present:

```bash
sudo dnf install kiwi-cli kiwi-systemdeps kiwi-systemdeps-iso-media \
  kiwi-systemdeps-bootloaders distribution-gpg-keys xorriso squashfs-tools
```

## Build recovery and evidence

The default workspace is `/var/tmp/aureaos-kiwi-build-<commit>`. It is deliberately preserved after failure.

If the root preparation completed and the later ISO-create phase failed, the same workspace can be reused:

```bash
RESUME=1 bash tools/iso/build-live-iso.sh
```

Resume is accepted only when the prepared-root marker and source-commit provenance match the current clean checkout. If preparation itself failed, use a new `BUILD_ROOT`; do not reuse a partially prepared root.

Never delete failed workspaces, logs, previous ISO candidates or reports unless explicitly requested.

## Boot architecture

KIWI NG owns the boot image layout. The ISO uses GRUB2 for the firmware boot paths and the KIWI Live dracut module for locating and mounting the compressed Live root. AureaOS does not hand-assemble an EFI system partition, create a custom UKI, or maintain a parallel bootloader generator.

The selected KIWI Live mode is `flags="overlay"`, which uses the KIWI-provided `kiwi-live` dracut module. The image's `filesystem="squashfs"` setting places the read-only Live root in a compressed SquashFS payload.

## Desktop integration

The Fedora root hook builds the native AureaOS desktop with the repository's locked Cargo dependency graph and the DRM/Vulkan feature path enabled by the desktop crate. Shader compilation uses Fedora's `glslang` package. The image includes the runtime graphics, input, session and firmware packages needed by the current desktop integration.

The hook fails the image preparation if:

- required source files or native development libraries are missing;
- the desktop does not compile;
- a shader cannot be compiled;
- the PAM systemd module or session integration is missing;
- required cursor/context-menu assets are absent or malformed;
- the desktop has unresolved shared-library dependencies;
- the systemd session unit is invalid or cannot be enabled.

Build-only compilers, headers, generators, source snapshots and Cargo caches are removed from the final Live root.

## Validation levels

A successful KIWI command is not proof that the image boots.

1. **Source validation:** shell syntax, XML schema, package resolution and KIWI prepare/create completion.
2. **ISO structural validation:** BIOS and UEFI El Torito entries, hybrid partition map, Live SquashFS and required AureaOS payload.
3. **Virtual boot validation:** QEMU/OVMF UEFI and legacy BIOS where supported by the generated image.
4. **Physical boot validation:** the exact published ISO starts through Ventoy on the target Lenovo and reaches the AureaOS desktop.
5. **Hardware validation:** pointer/input devices, DRM/KMS, Vulkan, networking, audio and display behavior on physical hardware.

The repository profile and scripts are committed, but no Fedora KIWI build or boot test has yet been reported as successful. Do not mark any later validation level complete without its actual output.

## References

- KIWI NG Live ISO: https://osinside.github.io/kiwi/example_use_cases/build_live_iso.html
- KIWI NG build process: https://osinside.github.io/kiwi/building_images/build_process.html
- KIWI NG image-description schema: https://osinside.github.io/kiwi/image_description/elements.html
- KIWI NG prepare: https://osinside.github.io/kiwi/commands/system_prepare.html
- KIWI NG create: https://osinside.github.io/kiwi/commands/system_create.html
- Fedora 45 KIWI package: https://packages.fedoraproject.org/pkgs/kiwi/kiwi-cli/fedora-45.html
- Fedora 45 KIWI Live dracut module: https://packages.fedoraproject.org/pkgs/kiwi/dracut-kiwi-live/fedora-45.html
- Fedora 45 shader compiler: https://packages.fedoraproject.org/pkgs/glslang/glslang/fedora-45.html
