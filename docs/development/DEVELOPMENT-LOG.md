# AureaOS Development Log

Last updated: 2026-11-29  
Primary branch: `main`  
Target base: Fedora Linux 45, x86_64  
Image factory: KIWI NG

## Product contract

AureaOS is a Linux distribution whose user-facing desktop and system applications are first-party project software. The base distribution supplies the kernel, firmware, service manager and package ecosystem; it does not define the desktop experience.

- Rust.
- Wayland only.
- Vulkan only.
- Smithay compositor.
- No X11 server, XWayland, OpenGL renderer, GNOME, KDE or Xfce desktop.
- Flatpak and Flathub for third-party applications.
- Strict modularity and single-responsibility source files.

## ISO factory migration — 2026-11-29

Selected Fedora Linux 45 as the Roma 1.0 base and KIWI NG as the sole initial image factory.

The new image pipeline:
1. Declarative Fedora 45 image description at `tools/iso/fedora/config.xml`.
2. KIWI `system prepare` creates the root tree.
3. KIWI `config.sh` compiles the Rust desktop, generates cursor/context-menu assets and configures the systemd/PAM session.
4. KIWI `system create` produces the Live ISO.
5. Structural validation checks the UEFI El Torito entry, Live SquashFS and AureaOS payload.
6. QEMU/OVMF and physical Ventoy tests are separate required gates.

Boot stack: GRUB2, dracut with `dracut-kiwi-live`, SquashFS with overlay. Secure Boot is not part of the initial Roma 1.0 validation target.

## Repository implementation

- `tools/iso/fedora/config.xml`: Fedora repositories, DNF5, package signature policy, package selection, KIWI Live type and GRUB2.
- `tools/iso/fedora/config.sh`: native desktop build, HEIF support, asset generation, session/PAM setup, runtime-library validation and build-tool cleanup.
- `tools/build/bootstrap-fedora.sh`: KIWI prepare wrapper.
- `tools/iso/build-live-iso.sh`: clean source snapshot, persistent workspace, prepare/create phases, guarded resume and artifact publication.
- `tools/iso/tests/validate-live-image.sh`: ISO structure and AureaOS payload validation.
- `.github/workflows/iso-build.yml`: privileged Fedora 45 build job with ISO artifact upload.
- English and Italian ISO documentation and internal handoff updated.

## CI evidence and current blocker

The first Fedora 45 image workflow successfully initialized the privileged Fedora container and installed the KIWI prerequisites. The build script then stopped before KIWI prepare because Git considered the mounted checkout an unsafe directory owned by the host runner user.

The workflow now explicitly adds `$GITHUB_WORKSPACE` to Git's safe-directory list before running the build. A subsequent workflow run must confirm the fix and proceed into the actual KIWI prepare/create phases.

No successful KIWI root preparation, desktop compilation, ISO creation, structural validation, QEMU boot or physical Ventoy boot is claimed yet.

## Next gates

1. Complete Fedora package resolution and KIWI prepare.
2. Compile the AureaOS desktop in the Fedora root tree and verify the systemd/PAM session.
3. Generate the ISO and pass structural validation.
4. Boot the exact ISO under QEMU/OVMF.
5. Boot the checksum-verified image from Ventoy on the target Lenovo.
6. Continue physical validation of pointer/input, DRM/KMS, Vulkan, networking and audio.

## Delivery rule

Never infer success from a command being added to the repository. Record the exact commit, workflow result, build logs, checksum and hardware test result. Preserve failed workspaces and candidate artifacts.

### Fedora 45 KIWI prepare corrections

The first real KIWI prepare attempt identified two concrete issues: the Wayland runtime package names were incorrect (now `libwayland-client` and `libwayland-server`), and KIWI's DNF5 backend passed legacy plugin names that Fedora 45 does not provide. A narrowly scoped process-local Python shim now removes only that obsolete argument. Repository metadata signature verification was also disabled for the Fedora metalink endpoints, while RPM package signature verification remains enabled.


### First Fedora 45 KIWI prepare progress

The latest run resolved Fedora packages, installed the target root tree and reached the native Rust desktop build inside KIWI prepare. Compilation stopped on an incorrect `_format` variable reference in the AVIF decoder branch. The source fix is committed; the next run must verify desktop compilation, complete KIWI prepare/create and pass structural ISO validation.
