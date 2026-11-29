# AureaOS ISO Factory — Internal Assistant Handoff

Last updated: 2026-11-29
Branch: `main`
Repository: `AleessandroCeccarelli/AureaOs`

## Product and platform contract

- AureaOS Roma 1.0 target: Fedora Linux 45, x86_64.
- First-party desktop: Rust and Wayland-native, using Smithay 0.7 plus the project-owned Vulkan renderer. XWayland is permitted as an optional compatibility layer. Keep Vulkan as preferred where hardware passes capability checks; plan a tested Smithay GLES2/EGL fallback for devices that do not.
- No Xorg desktop/session or GNOME/KDE/Xfce dependency in the target image. Optional XWayland compatibility is allowed. The project-owned Vulkan renderer remains preferred; a Smithay GLES2/EGL fallback is permitted and should be implemented for broader GPU compatibility.
- Native session is launched by `aurea-desktop.service` on tty1 and registered with systemd-logind through PAM.
- GRUB2 is the selected UEFI bootloader for the Live ISO; systemd-boot is not being pursued for Roma 1.0.
- KIWI NG builds the root tree and Live ISO; dracut with `dracut-kiwi-live` provides the Live root discovery/mount path.
- KIWI Live mode is `flags="overlay"` with a SquashFS root.
- Secure Boot is outside the first Roma 1.0 validation target.

## Current source of truth

- `tools/iso/fedora/config.xml`: Fedora repositories, DNF5, package selection, KIWI Live ISO and GRUB2 settings.
- `tools/iso/fedora/config.sh`: desktop compilation, assets, session/PAM integration and build-tool cleanup.
- `tools/build/bootstrap-fedora.sh`: KIWI `system prepare` wrapper.
- `tools/iso/build-live-iso.sh`: clean source snapshot, persistent workspace, prepare/create orchestration, resume guard, validation and artifact publication.
- `tools/iso/tests/validate-live-image.sh`: UEFI El Torito, Live SquashFS and AureaOS payload validation.
- `docs/architecture/FEDORA-BASE.md`: base distribution and image composition.
- `docs/architecture/GRUB2-AND-DRACUT-BOOT.md`: boot architecture.
- `docs/development/ISO-FACTORY.md`: English operating procedure.
- `docs/it/ISO-FACTORY.md`: Italian operating procedure.
- `tools/iso/BUILD-STRATEGY.md`: architectural decision and research references.

## Required workflow

1. Read this file and the ISO Factory documents before changing the image pipeline.
2. Work on `main` unless the project owner explicitly changes that rule.
3. Inspect the exact current files on GitHub before editing; do not assume previous content or paths.
4. Keep the image definition declarative and modular. Do not recreate a custom EFI/UKI/El Torito generator.
5. Preserve failed workspaces, logs and candidate images. Never clean them without explicit permission.
6. Do not claim a build, test, validation or physical boot succeeded unless its output was actually observed.
7. Update this handoff and both language-specific ISO procedures whenever the pipeline changes.

## Build command

On a clean Fedora checkout:

```bash
bash tools/iso/build-live-iso.sh
```

The coordinator installs official Fedora KIWI prerequisites when required, snapshots the exact clean Git commit, stages that snapshot into the temporary KIWI description, runs `system prepare`, and then `system create`.

If and only if prepare completed and create failed, resume with the same workspace:

```bash
RESUME=1 bash tools/iso/build-live-iso.sh
```

A failed prepare is not resumable. Use a new `BUILD_ROOT` for another prepare attempt.

Default output: `~/Documenti`.
Default workspace: `/var/tmp/aureaos-kiwi-build-<commit>`.

## Validation gates

- Fedora package resolution and KIWI prepare completion.
- Native AureaOS desktop compilation and session integration in the target root.
- KIWI create completion.
- Structural ISO validation: UEFI El Torito, Live SquashFS, AureaOS executable, session unit and cursor themes.
- QEMU/OVMF UEFI boot.
- Physical Ventoy boot on the target Lenovo.
- Hardware validation: pointer, touchpad, touchscreen, tablet, DRM/KMS, Vulkan, networking and audio.

A successful ISO build and structural validator are not proof of a successful hardware boot. The first Fedora/KIWI end-to-end build and all boot tests remain pending until actual logs are supplied. The 2026-11-29 Actions run failed during Fedora package resolution because the profile used nonexistent package names `wayland-libs-client` and `wayland-libs-server`; these were corrected to `libwayland-client` and `libwayland-server` in commit `13dabb97ab584395c9ef0e061e88f37c55f37f6a`. A new run must verify package resolution.

## Pragmatic decisions

See `tools/iso/BUILD-STRATEGY.md` for the researched decisions: GRUB2 stays; XWayland is permitted optionally; host Xfce is not a build blocker; Smithay stays. AureaOS already owns a substantial Vulkan renderer/DRM scanout implementation; keep it, but plan a Smithay GLES2/EGL fallback for GPUs that cannot satisfy its Vulkan 1.3/DMA-BUF requirements.

The laptop's exact Fedora version must be identified locally. Fedora 44 is supported and can build the Fedora 45 image; do not reinstall the host solely to change desktop environments. With 8 GB RAM / dual-core AMD A9, use one Cargo build job and prefer physical Ventoy boot over QEMU.

## Research references

- KIWI NG 11.1.24 documentation: https://osinside.github.io/kiwi/
- Live ISO: https://osinside.github.io/kiwi/example_use_cases/build_live_iso.html
- Build process: https://osinside.github.io/kiwi/building_images/build_process.html
- Image schema: https://osinside.github.io/kiwi/image_description/elements.html
- Prepare: https://osinside.github.io/kiwi/commands/system_prepare.html
- Create: https://osinside.github.io/kiwi/commands/system_create.html
- Fedora 45 KIWI CLI: https://packages.fedoraproject.org/pkgs/kiwi/kiwi-cli/fedora-45.html
- Fedora 45 KIWI Live module: https://packages.fedoraproject.org/pkgs/kiwi/dracut-kiwi-live/fedora-45.html
- Fedora 45 glslang: https://packages.fedoraproject.org/pkgs/glslang/glslang/fedora-45.html
- Fedora 45 systemd PAM module: https://packages.fedoraproject.org/pkgs/systemd/systemd-pam/fedora-45.html
- Fedora 45 libseat: https://packages.fedoraproject.org/pkgs/seatd/libseat/fedora-45.html

## Fedora 45 / KIWI DNF5 compatibility

- Fedora 45 Wayland runtime package names are `libwayland-client` and `libwayland-server`; do not use `wayland-libs-client/server`.
- KIWI's DNF5 backend appends the legacy plugin selector `--disable-plugin=priorities,versionlock`. Fedora 45 DNF5 has no such plugins (versionlock is built in) and rejects unmatched plugin names. The build invokes KIWI with `PYTHONPATH=tools/iso/kiwi-compat`; `sitecustomize.py` removes only that obsolete argument in-process. It does not modify the installed KIWI package.
- Do not enable Fedora `repository_gpgcheck` for these metalink repos: the configured endpoints do not provide signed `repomd.xml.asc` metadata. Keep RPM package signature checking enabled with the Fedora 45 primary key.
