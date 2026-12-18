<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS ISO Factory

**Status (10 December 2026):** Fedora 45 + KIWI NG remains the selected image factory. The December 7–8 session subsequently observed the AureaOS desktop running on physical Lenovo hardware; this supersedes the older blanket statement that no physical desktop boot had succeeded. However, the available record does not identify a fresh KIWI image build, checksum and exact source commit for that observed session. Do not infer current ISO reproducibility or structural validation from the desktop observation. Record KIWI prepare/create, validator output, artifact checksum, QEMU result and physical boot separately for each exact candidate.  
**Last reviewed:** 2026-12-10  
**Repository:** `AleessandroCeccarelli/AureaOs`  
**Only working branch:** `main`. All implementation, documentation, fixes, integration and release preparation happen directly on `main`; no alternate development branches are used.  
**Target platform:** Fedora Linux 45, x86_64

This document is the operating procedure for turning a clean, committed AureaOS source snapshot into a Live ISO. The machine-readable source of truth is `tools/iso/fedora/config.xml`; the architecture and package policy are documented in [Fedora Base](../architecture/FEDORA-BASE.md).

## 1. Selected build architecture

- Fedora Linux 45 Stable and DNF5.
- KIWI NG as the image builder.
- KIWI `system prepare` to bootstrap and configure the root tree.
- KIWI `system create` to generate the Live ISO.
- dracut with `dracut-kiwi-live` and KIWI's `flags="overlay"` Live path.
- SquashFS for the read-only Live root.
- GRUB2 and KIWI's generated standard UEFI layout (`firmware="efi"`; Secure Boot is disabled for Roma 1.0), with `gfxterm`, firmware-preferred video mode and explicit fallbacks.
- Kernel recovery console remains on the physical virtual terminal (`console=tty0`); do not add a serial console unless a real serial terminal is configured.
- No custom UKI, manually sized EFI image, hand-written El Torito catalog, or separate ISO mastering stage.
- Shell identity: `config.sh` writes `/etc/hostname` (`aureaos`) and `/etc/profile.d/aurea-prompt.sh` (interactive bash prompt `[user@AureaOS dir]$`, plus the OSC 133 marks used by Aurea Terminal for prompt navigation and long-command notifications). `validate-live-image.sh` checks both. These are source/validator changes; a rebuilt image has not been produced or booted to confirm them.

The build host and image target are both Fedora Linux 45 x86_64. The ISO coordinator rejects a different host release. No desktop environment is installed in the target image: the graphical session is AureaOS.

## 2. Host prerequisites

The build coordinator installs these official Fedora packages if `kiwi-ng` is not available:

```bash
sudo dnf install kiwi-cli kiwi-systemdeps kiwi-systemdeps-iso-media \
  kiwi-systemdeps-bootloaders distribution-gpg-keys xorriso squashfs-tools mtools dracut
```

The builder also needs sufficient free disk space for the Fedora root tree, Cargo compilation and the final SquashFS/ISO. Keep the build workspace outside the Git repository.

## 3. Build the ISO

Start from a clean, committed checkout of the exact approved commit on `main`. `main` is the only working branch; if the checkout is elsewhere, stop rather than switching branches or merging work:

```bash
test "$(git branch --show-current)" = "main" || { echo "AureaOS builds must run from main" >&2; exit 1; }
git status --short --branch
git pull --ff-only origin main
git status --short --branch
git rev-parse HEAD

bash tools/iso/build-live-iso.sh
```

The build refuses dirty or untracked source trees. It creates an immutable source snapshot from the exact commit, stages it into a temporary KIWI description, prepares the Fedora root tree, builds the AureaOS desktop, creates the Live ISO and validates the resulting artifact.

Default output directory: `~/Documenti`.

Expected published artifacts after a successful run:

- `AureaOS-<build-id>.iso` — immutable build candidate.
- `AureaOS-<build-id>.iso.sha256` — candidate checksum.
- `AureaOS-<build-id>.manifest.json` — source and validation metadata.
- `AureaOS.iso` — stable convenience alias.
- `AureaOS.iso.sha256` — stable alias checksum.

## 4. Prepare and create phases

The coordinator deliberately separates KIWI's two phases:

1. `tools/build/bootstrap-fedora.sh` calls `kiwi-ng system prepare`.
2. The KIWI `config.sh` hook builds and installs the native AureaOS desktop, generates the selected cursor and context-menu assets, configures the systemd/PAM session and removes build-only tools.
3. After the prepared-root marker is written, `kiwi-ng system create` generates the ISO.

If the prepare phase fails, its workspace is preserved and must not be reused as a valid root. Choose a new `BUILD_ROOT` for a fresh attempt.

If prepare completed and only the create phase failed, reuse the prepared root:

```bash
RESUME=1 bash tools/iso/build-live-iso.sh
```

Resume checks the exact source commit and the successful-prepare marker before reusing the root tree. Every create attempt gets a separate result directory so previous logs and partial artifacts remain available.

## 5. Automatic validation

The production validator is `tools/iso/validate-live-image.sh`; the ISO coordinator invokes it after KIWI `system create` and before publishing the candidate or stable alias. It is an image-integrity utility, not a source test suite.

The validator checks:

- The extracted El Torito UEFI FAT image and `EFI/BOOT/BOOTX64.EFI`.
- The EFI `earlyboot.cfg` chain to the generated GRUB menu.
- The generated `/boot/grub2/grub.cfg`, graphical terminal and configured video modes.
- The kernel command line, including physical console and KIWI Live root parameters.
- The ISO volume ID against `root=live:CDLABEL=CDROM`.
- The actual kernel and initramfs files, including the presence of the `kiwi-live` dracut module. The validator deliberately does not assert exact internal script paths that have not been verified against Fedora 45's generated initramfs.
- UEFI El Torito boot entry.
- KIWI Live SquashFS payload.
- AureaOS desktop executable and session launcher.
- AureaOS systemd session unit.
- Light and dark cursor theme metadata.
- AureaOS product identity and Fedora compatibility metadata.

A failed check prevents publication of the stable `AureaOS.iso` alias.

## 6. Product identity and desktop assets

The KIWI `config.sh` hook installs the native desktop and its generated light/dark Xcursor themes. The default AureaOS wallpaper is embedded in the compositor binary at compile time from `Aurea-Design/resources/wallpapers/aureaos-blue-flow.jpg`; it does not require a separate runtime file copy. The hook writes `/usr/lib/os-release` with `ID=aureaos`, `ID_LIKE=fedora` and the AureaOS Roma 1.0 display name. Fedora package compatibility remains discoverable through `ID_LIKE` while the running image identifies itself as AureaOS.

## 7. Required boot tests

Structural validation is only the first gate. Before calling the ISO bootable:

1. Verify the candidate checksum.
2. Write that exact ISO directly to a USB stick with Fedora Media Writer.
3. Boot it on the target Lenovo in UEFI mode; do not use Ventoy for the primary acceptance test.
4. At the GRUB menu, press `c`, run `videoinfo`, and record the modes exposed by the firmware. Confirm that the menu uses the best available full-screen mode.
5. If the normal entry stalls, try KIWI's generated failsafe entry only as a diagnostic console boot. KIWI appends `nomodeset` and runlevel `3`; this disables normal kernel mode-setting and boots to text mode. It is **not** equivalent to Fedora's graphical “basic graphics” mode and does not prove that the AureaOS desktop can run without the native DRM/GBM/EGL path. Record whether the kernel and Live root reach the recovery console.
6. If the Live boot still stalls, edit the kernel line for one diagnostic boot and append `rd.shell rd.debug rd.kiwi.debug=1 log_buf_len=1M`. Capture `/run/initramfs/rdsosreport.txt`, `/run/initramfs/init.log`, `/run/initramfs/log/boot.kiwi`, `journalctl -b`, `dmesg` and `/proc/cmdline`.
7. Confirm the AureaOS desktop appears and record the complete boot result.
8. Continue with pointer/input, DRM/KMS, EGL/GLES and hardware validation.
9. Test Ventoy separately only as an additional compatibility path.

Do not infer physical boot success from a successful KIWI build or ISO structural report.

## 8. Preservation policy

- Keep failed workspaces and logs.
- Keep previous candidate ISOs and manifests.
- Never overwrite a candidate with the same build ID.
- Do not remove or clean a workspace unless explicitly requested.
- Record the exact source commit and build tool version for every candidate.
- Use `main` exclusively for all project-owned work. If the checkout is not on `main`, stop and report it; do not create or switch to another branch. Production ISO builds remain gated to the approved, clean `main` commit by the build coordinator.

## 9. Current status

The Fedora 45 KIWI image description, Fedora root bootstrap, desktop integration hook, ISO coordinator and structural validator are committed. The current source commit `9c71839c4fd82d2fac84e8f2348053c8d2be449b` passed all four source CI jobs in run `47328768897`. The additional tty2 getty enablement validation and its ShellCheck correction are included in source commit `1dfb8c700addd4fecfef518c03973146d32f5c8f`; its CI run is `47344433370`. These source CI runs do not build or validate an ISO. `.github/workflows/iso-build.yml` remains manual and is reserved for remote diagnostic builds. The production ISO is intended to be built natively on the Fedora 45 workstation, with output under `~/Documenti`. No KIWI prepare/create result for the current source is recorded: ISO generation, structural validation, QEMU boot and direct Lenovo boot remain pending. Earlier physical attempts stalled before reaching the desktop, including a Ventoy initramfs failure and a separate Fedora Media Writer attempt with boot messages and reduced GRUB display. Those historical failures must not be presented as the state of a newly built image. This 4 December checkpoint is historical. The desktop was subsequently observed on Lenovo hardware on 7–8 December; that observation does not identify or certify a newly built ISO. Before the next release candidate, record a fresh native build, structural validation, checksum, exact commit and direct UEFI boot result. Quaero, Fides and other first-party applications are intentionally outside this initial bootable-desktop milestone.

### Fedora 45 compatibility shim

The build coordinator passes `tools/iso/kiwi-compat` as `PYTHONPATH` to KIWI. Its `sitecustomize.py` removes the obsolete DNF5 argument `--disable-plugin=priorities,versionlock` from KIWI's runtime argument vector. Fedora 45 DNF5 does not provide these legacy plugin names, and rejects attempts to disable unmatched plugins. The shim is process-local, does not alter the installed KIWI package, and becomes a no-op if upstream removes the argument.

Fedora metalink repositories are configured with RPM package-signature verification enabled. Repository metadata signature verification is not enabled because the selected Fedora metalink endpoints do not publish signed `repomd.xml.asc` files.
