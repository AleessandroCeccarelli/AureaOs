# TurboJPEG compatibility probe

This directory contains a small C probe for the legacy TurboJPEG API used by AureaOS media integration. It verifies header detection, decode output and runtime linking against the exact target library.

## Fedora 45 target

The target package set is:
- Runtime: `turbojpeg`
- Development: `turbojpeg-devel`

Install on a Fedora 45 build host:

```bash
sudo dnf install gcc binutils turbojpeg-devel
```

Compile and run from the repository root:

```bash
cc -std=c11 -Wall -Wextra -Werror -O2 \
  tools/dependencies/jpeg/turbojpeg-abi-probe.c \
  -o /tmp/aurea-turbojpeg-probe -lturbojpeg

ldd /tmp/aurea-turbojpeg-probe
/tmp/aurea-turbojpeg-probe \
  aurea-human-interfaces/resources/wallpapers/aureaos-blue-flow.jpg
```

Fedora 45 package metadata records TurboJPEG 3.1.4.1-2.fc45 and the `pkgconfig(libturbojpeg)` development capability:
- https://packages.fedoraproject.org/pkgs/libjpeg-turbo/turbojpeg/fedora-45.html
- https://packages.fedoraproject.org/pkgs/libjpeg-turbo/turbojpeg-devel/fedora-45.html

The GitHub Actions workflow `.github/workflows/turbojpeg-abi.yml` compiles and runs this probe inside a Fedora 45 container. The successful run validates this probe and the committed JPEG asset only; it does not approve the Rust FFI adapter or replace review of the headers, exported symbols, runtime package and decoder security boundary.

## ABI note

TurboJPEG 2.1.x does not define `TJCS_DEFAULT` or `TJCS_UNKNOWN` in its legacy colorspace enum. The probe initializes the output-only `jpegColorspace` integer to `-1`; `tjDecompressHeader3()` writes the detected value on success. Do not substitute a newer TurboJPEG 3.x enum constant when checking compatibility with older runtime deployments.
