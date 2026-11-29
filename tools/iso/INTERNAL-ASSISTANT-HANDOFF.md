# AureaOS ISO Factory — Internal Assistant Handoff

Last updated: 2026-11-29  
Branch: `main`  
Repository: `AleessandroCeccarelli/AureaOs`

## Product and platform contract

- AureaOS Roma 1.0 target: Fedora Linux 45, x86_64.
- First-party desktop: Rust, Wayland-only, Vulkan-only, Smithay 0.7.
- No X11 server, XWayland, OpenGL/GLES/EGL renderer, Pixman fallback, GNOME, KDE or Xfce desktop dependencies.
- Native session is launched by `aurea-desktop.service` on tty1 and registered with systemd-logind through PAM.
- GRUB2 is the selected UEFI bootloader for the Live ISO.
- KIWI NG builds the root tree and Live ISO; dracut with `dracut-kiwi-live` provides the Live root discovery/mount path.
- KIWI Live mode is `flags="overlay"` with a SquashFS root.
- Secure Boot is outside the first Roma 1.0 validation target.
- Do not relax the graphics/input architecture to make the ISO build easier. The project-owned Vulkan renderer remains the only renderer.

## Current source of truth

- `tools/iso/fedora/config.xml`: Fedora repositories, DNF5, package selection, KIWI Live ISO and GRUB2 UEFI settings.
- `tools/iso/fedora/config.sh`: desktop compilation, embedded default wallpaper, cursor/context-menu assets, AureaOS `/usr/lib/os-release` identity, session/PAM integration and build-tool cleanup.
- `tools/iso/kiwi-compat/sitecustomize.py`: process-local KIWI DNF5 compatibility shim for Fedora 45.
- `tools/build/bootstrap-fedora.sh`: KIWI `system prepare` wrapper.
- `tools/iso/build-live-iso.sh`: clean source snapshot, persistent workspace, prepare/create orchestration, resume guard, validation and artifact publication.
- `tools/iso/tests/validate-live-image.sh`: UEFI El Torito, Live SquashFS and AureaOS payload validation.
- `docs/architecture/FEDORA-BASE.md`: base distribution and image composition.
- `docs/architecture/GRUB2-AND-DRACUT-BOOT.md`: UEFI boot architecture.
- `docs/development/ISO-FACTORY.md`: English operating procedure.
- `docs/it/ISO-FACTORY.md`: Italian operating procedure.
- `tools/iso/BUILD-STRATEGY.md`: architecture decisions and research references.

## Required workflow

1. Read this file and the ISO Factory documents before changing the image pipeline.
2. Work on `main` unless the project owner explicitly changes that rule.
3. Inspect exact current files on GitHub before editing; do not assume previous content or paths.
4. Keep the image definition declarative and modular. Do not recreate a custom EFI/UKI/boot-catalog generator.
5. Preserve failed workspaces, logs and candidate images. Never clean them without explicit permission.
6. Do not claim a build, test, validation or physical boot succeeded unless its output was actually observed.
7. Preserve the strict product contract: no X11/XWayland/OpenGL/GLES/Pixman fallback; Wayland and Vulkan only.
8. Update this handoff and both language-specific ISO procedures whenever the pipeline changes.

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

## Fedora 45 / KIWI DNF5 compatibility

- Fedora 45 Wayland runtime package names are `libwayland-client` and `libwayland-server`; do not use `wayland-libs-client/server`.
- KIWI's DNF5 backend appends the obsolete plugin selector `--disable-plugin=priorities,versionlock`. Fedora 45 DNF5 does not provide these legacy plugin names (versionlock is built in) and rejects unmatched plugin names. The build invokes KIWI with `PYTHONPATH=tools/iso/kiwi-compat`; `sitecustomize.py` removes only that argument in-process. It does not modify the installed KIWI package.
- Fedora metalink repositories do not publish signed `repomd.xml.asc` metadata. Do not enable repository metadata signature verification for these endpoints; keep RPM package signature verification enabled with the Fedora 45 primary key.

## Validation gates

- Fedora package resolution and KIWI prepare completion.
- Native AureaOS desktop compilation and session integration in the target root.
- KIWI create completion.
- Structural ISO validation: UEFI El Torito, Live SquashFS, AureaOS executable, session unit and cursor themes.
- QEMU/OVMF UEFI boot.
- Physical Ventoy boot on the target Lenovo.
- Hardware validation: pointer, touchpad, touchscreen, tablet, DRM/KMS and Vulkan.

A successful ISO build and structural validator are not proof of a successful hardware boot. The first Fedora/KIWI end-to-end build and all boot tests remain pending until actual logs are supplied. The image hook now writes the AureaOS product identity (`ID=aureaos`, `ID_LIKE=fedora`) to `/usr/lib/os-release`, matching the structural validator; the GitHub ISO artifact upload paths now include the actual run-specific workspace suffix.

## Research references

- KIWI NG documentation: https://osinside.github.io/kiwi/
- Live ISO: https://osinside.github.io/kiwi/example_use_cases/build_live_iso.html
- Build process: https://osinside.github.io/kiwi/building_images/build_process.html
- Image schema: https://osinside.github.io/kiwi/image_description/elements.html
- Prepare: https://osinside.github.io/kiwi/commands/system_prepare.html
- Create: https://osinside.github.io/kiwi/commands/system_create.html
- Fedora 45 KIWI CLI: https://packages.fedoraproject.org/pkgs/kiwi/kiwi-cli/fedora-45.html
- Fedora 45 KIWI Live module: https://packages.fedoraproject.org/pkgs/kiwi/dracut-kiwi-live/fedora-45.html
- Fedora 45 libwayland client: https://packages.fedoraproject.org/pkgs/wayland/libwayland-client/
- Fedora 45 libwayland server: https://packages.fedoraproject.org/pkgs/wayland/libwayland-server/

## Latest Fedora build evidence

A Fedora 45 KIWI run successfully passed package resolution and target-root installation, then reached Cargo compilation inside the KIWI `config.sh` hook. It failed on an undefined `_format` identifier in the AVIF decoder branch; the code fix is committed. Follow-up repository changes add the product release identity expected by the ISO validator and correct CI artifact paths for run-specific workspaces. Next run must confirm desktop compilation, KIWI prepare/create and structural validation; no ISO success is claimed yet.
