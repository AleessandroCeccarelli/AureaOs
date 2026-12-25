<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Dependency Register

## Authority and scope

**Fedora Linux 45, x86_64, is the target system platform and package compatibility authority for AureaOS Roma 1.0.** The Fedora workstation is also the intended image-build host. The first-party desktop remains Rust, Wayland-only and legacy compositor backend-based, with legacy compositor backend GLES2/EGL as the sole compositor renderer and no software-renderer fallback. No X11 server, XWayland, GNOME, KDE or Xfce desktop is part of the target.

This register distinguishes an architectural selection from a package that has been verified, compiled, installed or tested. Fedora official Fedora 45 and updates repositories are the only configured target-image package sources. Third-party repositories and Flatpak remotes are not enabled in the current image. Unknown values are explicitly marked **Not verified**.

## Product identity and Fedora trademark boundary

| Purpose | Fedora 45 package | Status / policy |
|---|---|---|
| Release-file baseline | `generic-release` | Selected in the KIWI bootstrap and image package sets as the trademark-safe alternative to `fedora-release`; AureaOS identity is applied by the image hook |
| Generic logo provider | `generic-logos` | Explicitly selected in the image package set to satisfy generic `system-logos` dependencies without installing the Fedora-branded provider; the AureaOS Plymouth theme supplies the visible boot artwork |
| Fedora branded release package | `fedora-release` | Must not be installed in the AureaOS branded image |
| Fedora logos and release notes | `fedora-logos`, `fedora-release-notes` | Must not be installed or redistributed in the AureaOS branded image; use AureaOS-owned assets and documentation |
| Fedora base repositories and signing keys | `fedora-repos`, `fedora-gpg-keys` | Retained only for Fedora package sourcing and RPM signature verification; no Fedora visual branding is included |

AureaOS uses its own product name, artwork and release identity. It is not represented as an official Fedora Spin or Fedora Remix. See the Fedora [Remix guidance](https://fedoraproject.org/wiki/Remix) and [secondary trademark guidelines](https://fedoraproject.org/wiki/Legal:Secondary_trademark_usage_guidelines).

## Flatpak availability

| Purpose | Fedora 45 package / remote | Policy |
|---|---|---|
| Flatpak client and runtime integration | `flatpak` | Included as Fedora-provided infrastructure |
| Third-party application catalogs | Flathub / external remotes | Not configured in the current Live image |

The current image deliberately avoids external application catalogs while the AureaOS desktop and first-party application infrastructure are being developed. Do not treat Flatpak package presence as an enabled app store.

## Image factory dependencies

| Purpose | Fedora 45 package/tool | Status | Evidence |
|---|---|---|---|
| Image builder | `kiwi-cli` | Available in Fedora 45. A KIWI artifact tied to the current source commit and checksum is not recorded in this register; see the ISO Factory evidence gate. | https://packages.fedoraproject.org/pkgs/kiwi/kiwi-cli/fedora-45.html |
| KIWI Live initramfs integration | `dracut-kiwi-live` | Available in Fedora 45. A desktop session was observed on Lenovo hardware on 7–8 December, but the exact ISO checksum and source commit were not recorded; boot acceptance of a current candidate remains unproven. | https://packages.fedoraproject.org/pkgs/kiwi/dracut-kiwi-live/fedora-45.html |
| ISO mastering | `xorriso` | Required on build host; installed by build prerequisites | Fedora package metadata must be checked during first build |
| SquashFS validation | `squashfs-tools` | Required on build host; installed by build prerequisites | Fedora package metadata must be checked during first build |
| Fedora signing keys | `distribution-gpg-keys` | Required by the image build description | Fedora package metadata must be checked during first build |

## Native desktop build and runtime dependencies

| Purpose | Fedora package | Scope | Status / evidence |
|---|---|---|---|
| Rust compiler | `rust` | Build only | Selected; exact Fedora 45 version to be recorded by first build |
| Cargo | `cargo` | Build only | Selected; exact Fedora 45 version to be recorded by first build |
| C compiler and build tools | `gcc`, `make`, `pkgconf-pkg-config` | Build only | Selected |
| Wayland runtime | `libwayland-client`, `libwayland-server` | Runtime | Fedora 45 packages confirmed |
| Wayland development | `wayland-devel`, `wayland-protocols-devel` | Build only | Selected; package resolution pending |
| Input development | `libinput-devel` | Build only | Selected; package resolution pending |
| Seat management | `libseat`, `libseat-devel` | Runtime / build | Fedora 45 package exists; version 0.9.3-2.fc45 observed for libseat | https://packages.fedoraproject.org/pkgs/seatd/libseat/fedora-45.html |
| DRM development | `libdrm-devel` | Build only | Selected; package resolution pending |
| GBM development | `mesa-libgbm-devel` | Build only | Selected; package resolution pending |
| XKB development | `libxkbcommon-devel` | Build only | Selected; package resolution pending |
| systemd integration | `systemd`, `systemd-pam`, `systemd-devel` | Runtime / build | Fedora 45 systemd-pam package exists and provides `/usr/lib64/security/pam_systemd.so` | https://packages.fedoraproject.org/pkgs/systemd/systemd-pam/fedora-45.html |
| HEIF / AVIF decoder | `libheif`, `libheif-devel` | Runtime / build | Fedora 45 package metadata confirms libheif 1.23.7 in updates; native build not yet executed | https://packages.fedoraproject.org/pkgs/libheif/libheif/fedora-45-updates.html |
| TurboJPEG runtime | `turbojpeg` | Runtime | Fedora 45 package exists; version 3.1.4.1-2.fc45 observed | https://packages.fedoraproject.org/pkgs/libjpeg-turbo/turbojpeg/fedora-45.html |
| TurboJPEG development | `turbojpeg-devel` | Build only | Fedora 45 package exists; provides `pkgconfig(libturbojpeg)` | https://packages.fedoraproject.org/pkgs/libjpeg-turbo/turbojpeg-devel/fedora-45.html |
| Cursor generation | `librsvg2-tools`, `xcursorgen` | Build only | Fedora 45 package metadata confirms both packages | https://packages.fedoraproject.org/pkgs/librsvg2/librsvg2-tools/fedora-45.html ; https://packages.fedoraproject.org/pkgs/xcursorgen/xcursorgen/fedora-45.html |
| Python asset helpers | `python3` | Build only | Selected; scripts use standard library |

Build-only packages and the repository source snapshot are removed from the final Live root after desktop compilation and validation. Runtime libraries required by the desktop remain installed.

## HEIF / AVIF decision

The selected decoder boundary is `aurea-media` using `libheif-rs 3.0.0` with Fedora's `libheif` 1.23.x package. Fedora 45 packages the decoder libraries as libheif plugin modules in the runtime package; do not carry over assumptions about separately packaged decoder plugins from other distributions.

The KIWI image profile includes `libheif` and `libheif-devel`; the desktop build enables the `heif` feature. This package selection is committed but has not yet been validated by a Fedora KIWI build. The security boundary, sequence rejection, memory limits and malformed-input tests remain mandatory.

## TurboJPEG decision

The selected native library is Fedora's `turbojpeg` runtime package with `turbojpeg-devel` for compilation. Fedora 45 metadata confirms `libturbojpeg.so.0` and `pkgconfig(libturbojpeg)`. The target image retains the runtime package and removes the development package after compilation.

## Approval and validation rules

- Package availability is not proof of a successful Rust link or runtime load.
- Every native dependency must be validated from the Fedora 45 repositories used by the KIWI image.
- Record exact NEVRA package versions in the build manifest after a real build.
- Verify runtime shared libraries with `ldd` inside the prepared image root.
- Do not install an X server or desktop environment to satisfy cursor asset generation. `xcursorgen` is a build-time asset generator; Xcursor is a data format.
- Resolve packages against Fedora's official Fedora 45 and updates repositories only. Do not add RPM Fusion, COPR, Flathub, testing or arbitrary third-party sources without an explicit product decision and corresponding image/documentation change.
- Proprietary GPU drivers and codecs require per-hardware, license, security and redistribution review before inclusion.
