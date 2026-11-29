# UKI initramfs validation — correction (2026-11-29)

## Finding

The Live image validator previously attempted to export the UKI `.initrd` section with:

```sh
ukify --section=".initrd:binary@$UKI_INITRD" inspect "$UKI"
```

This is not an extraction operation. In systemd's `ukify` interface, `inspect` reports UKI section metadata; `--section` is a build-time option for adding a section. It is not a binary section export operation.

## Correction published

Commit: `73c57fe189217e921c4014b097b37b96bece5d48`

File: `tools/iso/tests/validate-live-image.sh`

The validator now extracts the exact PE/COFF section using GNU binutils:

```sh
objcopy --dump-section ".initrd=$UKI_INITRD" "$UKI"
```

It then checks that the extracted file is non-empty and passes that exact embedded initramfs to `lsinitramfs`, retaining the existing `scripts/live` assertion. `objcopy` is now an explicit validator prerequisite.

## Format notes from authoritative documentation

- systemd `ukify` documents `inspect` as section inspection, including section names, sizes and digests; it does not define it as a section-export command: https://www.freedesktop.org/software/systemd/man/latest/ukify.html
- GNU `objcopy --dump-section` copies a named section's contents to a file: https://sourceware.org/binutils/docs/binutils/objcopy.html
- Debian Trixie's `unmkinitramfs` supports one or more uncompressed CPIO archives optionally followed by a compressed CPIO archive: https://manpages.debian.org/trixie/initramfs-tools-bin/unmkinitramfs.8.en.html
- The Linux kernel documents initramfs as a CPIO-based concatenation format: https://www.kernel.org/doc/html/latest/driver-api/early-userspace/buffer-format.html

The observed initial `070701` CPIO signature is therefore not evidence of corruption by itself. The validator must inspect the bytes actually stored in the UKI `.initrd` section.

## Verification status and next action

- GitHub source modification is published on `main`.
- Static source review only; no Fedora `bash -n`, ISO rebuild, validator execution, or Ventoy hardware test has been performed by ChatGPT.
- User should pull `main` and rerun the existing build workflow. If validation advances past UKI initramfs listing, continue with the next reported failure; do not assume the whole ISO or Ventoy boot is fixed until those tests pass.
