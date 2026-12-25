# AureaOS ISO Factory — Historical Internal Handoff Archive

> **Historical archive — not the current operational handoff.** This file preserves dated diagnostic notes and decisions from the ISO work of 4–6 December 2026. Its branch instructions, deadlines, boot status and proposed next actions are superseded. The desktop was subsequently observed running on physical Lenovo hardware during the 7–8 December session. For current architecture and evidence levels, consult [Documentation Maintenance](../../docs/development/DOCUMENTATION-MAINTENANCE.md), [ISO Factory](../../docs/development/ISO-FACTORY.md), [Build Strategy](BUILD-STRATEGY.md), and the current branch source. Do not execute old instructions in this archive without rechecking them against current source and user approval.

Last updated as historical material: 2026-12-06  
Historical branch context: `main`  
Repository: `AleessandroCeccarelli/AureaOs`

## Universal graphics hardware policy — 6 December 2026

The Fedora 45 KIWI image now explicitly installs `kernel-modules` and the split Fedora GPU firmware packages `amd-gpu-firmware`, `intel-gpu-firmware` and `nvidia-gpu-firmware`, in addition to `linux-firmware`. `tools/iso/fedora/config.sh` fails image preparation if these packages are missing. This is a universal package policy, not a driver selection for the development laptop: kernel/udev must bind the matching in-tree driver at runtime. Fedora's AMD firmware package covers both `amdgpu` and legacy `radeon`; the recovery diagnostic now reports both. The package-set change is source-reviewed only and remains unverified until KIWI build, ISO inspection and boot on more than one GPU family.

The red AMD driver `FAILED` message observed on the Lenovo is not enough to identify a root cause. The exact kernel log line and GPU PCI ID are still required. A non-fatal failure from one GPU subcomponent must not be conflated with failure to create a DRM card, initialize GBM/EGL/GLES, or present a legacy compositor backend output.

## 6 December 2026 — boot-chain and ISO publication hardening

- aurea-desktop.service now orders after systemd-udev-trigger.service.
- aurea-live-session waits for `udevadm settle --timeout=15` after the DRM card node appears, and records the relevant udev properties for each card before launching the desktop. This reduces the race between device-node creation and legacy compositor backend's `udev::primary_gpu("seat0")` discovery. It does not replace a real boot diagnostic.
- The structural image validator was restored as `tools/iso/validate-live-image.sh`, outside a test directory. `tools/iso/build-live-iso.sh` now runs it against KIWI's generated ISO before copying or publishing any candidate. The JSON manifest records `structural_validation: passed` only after that command succeeds.
- `.github/workflows/iso-build.yml` is manual-only and read-only. It is reserved for remote diagnostics; the production ISO must be built natively on Fedora 45 and saved to `~/Documenti`. The workflow no longer regenerates and pushes `Cargo.lock` automatically.
- No test suite, KIWI build, validator execution, QEMU boot, or physical boot was run as part of these source edits.
- A source scan found two stray module-scope semicolons in `components/aurea-compositor/src/server/udev_events.rs`; they were removed in commit `cef4ab13b09802a55d61203ea47870be5ddc29be`. No Rust build was run afterward, so the workspace compile status is still unknown.

**Unresolved runtime evidence:** the earlier QEMU logs are incomplete. One run showed the desktop service starting while the session wrapper waited for DRM; another reached the AureaOS banner/kernel login stage but timed out waiting for the service-start message. The exact `/dev/dri` inventory, udev properties, logind seat state, libseat error and first EGL/GLES error are not available. Do not infer the final cause from the source alone.

## Historical release-critical checkpoint — 2026-12-04 (superseded)

**Expired historical priority: deliver and physically boot a Fedora 45 Live ISO by 5 December 2026. Do not divert into Launcher feature work until this acceptance gate is passed.**

The exact current source HEAD is the source of truth. CI run `47328768897` passed all four source jobs on commit `9c71839c4fd82d2fac84e8f2348053c8d2be449b`: Rust formatting, dependency audit, Fedora 45 media/desktop compatibility and Fedora 45 workspace/DRM+GLES checks. A follow-up validator change for the enabled tty2 recovery getty exposed a ShellCheck quoting warning in run `47344064964`; the quoting was corrected in commit `1dfb8c700addd4fecfef518c03973146d32f5c8f`, with full CI in run `47344433370`. This confirms source checks only, not KIWI build or physical boot.

The current image build path is `tools/iso/fedora/config.xml` → `tools/build/bootstrap-fedora.sh` / KIWI `system prepare` → `config.sh` native desktop build and systemd/PAM integration → KIWI `system create` → `tools/iso/validate-live-image.sh` → checksum/manifest publication to `~/Documenti`. The coordinator now calls the structural validator before any ISO publication.

**Known critical uncertainty:** there is no verified current KIWI ISO, no current structural validation report, and no physical Lenovo boot. A previous direct-written USB stalled after kernel startup; a separate Ventoy attempt failed during dracut Live-root discovery. Do not assume either historical failure is fixed by later GRUB/console edits. Build a fresh ISO from the exact clean `main` HEAD, retain workspace/logs, then diagnose the first failing stage from captured output rather than guessing.

**Acceptance scope:** the features actually implemented now — AureaOS wallpaper, legacy compositor backend desktop presentation, native pointer, Dock/Launcher artwork, context menu, and power confirmation — only if the physical boot reaches them. Quaero, Fides, app search/grid and unimplemented application services are explicitly deferred.

**No false success claims:** CI green is not an ISO; KIWI create success is not a boot; structural validation is not physical hardware validation. Report each gate separately.

## Product and platform contract

- AureaOS Roma 1.0 target: Fedora Linux 45, x86_64.
- First-party desktop: Rust, Wayland-only, legacy compositor backend.
- Approved graphics direction: legacy compositor backend GLES2 renderer through EGL, using GBM-backed DRM/KMS presentation, is the sole rendering path for Roma 1.0.
- No Pixman, CPU, Vulkan or other renderer fallback is planned. Do not confuse the removed unregistered custom renderer with the active legacy compositor backend GLES2/EGL path; keep legacy compositor backend GLES2/EGL as the sole renderer.
- No X11 server, XWayland, GNOME, KDE or Xfce desktop dependencies.
- Native session is launched by `aurea-desktop.service` on tty1 and registered with systemd-logind through PAM. An independent `getty@tty2.service` is enabled with automatic local login as `aurea-recovery`; the account is in `wheel` and has passwordless sudo for this isolated, offline Live recovery console. `Ctrl+Alt+F2` is the intended VT switch, pending physical boot verification.
- GRUB2 is the selected UEFI bootloader for the Live ISO.
- KIWI NG builds the root tree and Live ISO; dracut with `dracut-kiwi-live` provides the Live root discovery/mount path.
- KIWI Live mode is `flags="overlay"` with a SquashFS root.
- Secure Boot is outside the first Roma 1.0 validation target.
- Do not relax the graphics/input architecture to make the ISO build easier. The compositor must use legacy compositor backend GLES2/EGL through GBM/DRM/KMS. Hardware without this working path is unsupported; report the missing capability.

## Current rendering-block status — 2026-12-04

**Status: implementation is connected at source level, but the first real desktop frame is not yet demonstrated. Do not mark the rendering/video block complete.**

The active path is legacy compositor backend GLES2/EGL on the same DRM node as GBM allocation and KMS presentation. `server/rendering.rs` dispatches frames to per-output `legacy compositor backendDrmOutput`; each output composes the wallpaper, mapped Wayland surface trees, native desktop artwork/overlays and compositor-owned cursor through legacy compositor backend's `DrmCompositor`. `legacy compositor backendOutputRegistry::on_vblank` routes completion by DRM node and CRTC. Mode changes use staged KMS transitions with VBlank acknowledgement and rollback. VT pause disables KMS planes before dropping presenters, GLES contexts and GBM devices; activation recreates GBM, EGL/GLES, native surfaces and presenters before publishing the refreshed display inventory.

**Recovery work just completed:** the deferred Udev/device-change retry path previously requeued a managed DRM device when its GLES renderer was missing, but never attempted to recreate GBM or retry EGL/GLES. That could leave a transient renderer initialization failure stuck indefinitely until a full session reactivation. Commit `cc2176d` now retries missing GBM registration first, then reconstructs the legacy compositor backend GLES2/EGL backend, refreshes linux-dmabuf feedback, and only then rebuilds KMS surfaces and presenters. Failed recovery remains queued and does not tear down the existing DRM device owner.

Wallpaper JPEG decoding and Xcursor parsing run in bounded workers; their decoded pixels are imported into renderer-local legacy compositor backend textures on the render thread with `TextureBuffer::from_memory`. This is not a separate asynchronous GPU-fence upload queue. The cursor has a built-in arrow fallback while its Xcursor asset is decoded.

**Immediate release target:** by 5 December 2026, produce a current Fedora 45 Live ISO that boots on the Lenovo and visibly demonstrates the AureaOS desktop: built-in wallpaper, physically moving pointer, Dock and Launcher. The Launcher search, Quaero, Fides and application grid are intentionally deferred; do not fabricate them or treat them as blockers. The existing Launcher power controls and context menu should be checked if the session reaches the desktop.

**Known evidence and unresolved boot issue:** the prior direct Fedora Media Writer test reached kernel/Live boot and stalled on repeating logs; Ctrl+Alt+F3 did not yield a usable console. A separate Ventoy attempt showed a `root=live:/dev/ventoy` dracut lookup error, but that does not explain the direct-written USB failure. GRUB2's reduced display mode and the post-kernel stall are separate investigations. The current handoff records the GRUB EFI mode selection and console-argument cleanup, but neither is proven to fix the observed boot failure. A new exact ISO must be built, checksum-verified, written directly with Fedora Media Writer, and its final dracut/systemd failure captured before changing boot configuration by guesswork.

**Remaining work, in priority order:**
1. **ISO production:** on the Fedora 45 laptop, update the clean `main` checkout and run `bash tools/iso/build-live-iso.sh`. Keep the KIWI workspace and logs. Require successful `system prepare`, native desktop build, `system create`, structural validation and SHA-256 generation. The ISO must land in `~/Documenti`.
2. **Lenovo boot acceptance:** write that exact checksum-verified ISO to USB and boot directly in UEFI mode. Confirm that the graphical session starts, wallpaper is visible, the physical pointer moves, and Dock/Launcher render. Test Launcher power controls/context menu where possible. Record the first failing boot stage if it does not reach the desktop.
3. **Runtime recovery:** once the first desktop is visible, exercise VT pause/resume, DRM device loss, connector hotplug/unplug, modeset rollback and multi-output VBlank completion.
4. **Grouped verification:** inspect the complete GitHub Actions run for the exact source commit. Do not add test-only scaffolding; prioritize runtime fixes.
5. **Deferred product work:** only after the base desktop is demonstrated, resume Launcher input/focus, Quaero search, Fides, application activation and the remaining Dock/Quick Settings services.

**Evidence boundary:** this source review confirms connected code paths and the recovery retry change; it does not prove current compilation, green CI, successful KIWI ISO creation, KMS scanout or physical display behavior. Never claim any of those without observing the corresponding result.

## Grouped CI and ISO gate — 2026-12-04

The desktop implementation commit `a5c54d68c0e82b8638fbceae7dadb4297a9f6742` passed all four jobs in run `47314904682`. ISO coordinator main-branch enforcement passed all four jobs in run `47321616679`; the structural validator checks passed in run `47321678952`; the latest complete source validation is run `47328768897` (4/4). The tty2 getty-link validator addition and its ShellCheck correction are in commit `1dfb8c700addd4fecfef518c03973146d32f5c8f`, with full CI in run `47344433370`.

No KIWI ISO run is recorded for the current source. Production ISO creation must be performed natively on the user's Fedora 45 workstation, with the result in `~/Documenti`. The agreed delivery deadline is 5 December 2026. Do not claim a current ISO exists or is structurally validated until the actual build and validator complete.

**Next action:** complete the pending CI run, then have the Fedora workstation pull the latest `main` and run `bash tools/iso/build-live-iso.sh`. Preserve the workspace and logs. The production ISO is built natively and saved to `~/Documenti`; it is not published to GitHub. Require successful KIWI prepare, desktop compilation, KIWI create, and structural validation before checksum verification and direct UEFI USB boot on the Lenovo.

Historical sections below retain dated migration notes and may describe earlier OpenGL ES/legacy states. The current status above and the active source files take precedence.

## Current source of truth

- `tools/iso/fedora/config.xml`: Fedora repositories, DNF5, package selection, KIWI Live ISO and GRUB2 UEFI settings.
- `tools/iso/fedora/config.sh`: desktop compilation, embedded default wallpaper, cursor/context-menu assets, AureaOS `/usr/lib/os-release` identity, session/PAM integration and build-tool cleanup.
- `tools/iso/kiwi-compat/sitecustomize.py`: process-local KIWI DNF5 compatibility shim for Fedora 45.
- `tools/build/bootstrap-fedora.sh`: KIWI `system prepare` wrapper.
- `tools/iso/build-live-iso.sh`: clean source snapshot, persistent workspace, prepare/create orchestration, resume guard, validation and artifact publication.
- `tools/iso/validate-live-image.sh`: UEFI El Torito, Live SquashFS, AureaOS payload, and tty2 recovery getty enablement/account linkage validation.
- `docs/architecture/FEDORA-BASE.md`: base distribution and image composition.
- `docs/architecture/GRUB2-AND-DRACUT-BOOT.md`: UEFI boot architecture.
- `docs/development/ISO-FACTORY.md`: English operating procedure.
- `docs/it/ISO-FACTORY.md`: Italian operating procedure.
- `tools/iso/BUILD-STRATEGY.md`: architecture decisions and research references.

## Required workflow

1. Read this file and the ISO Factory documents before changing the image pipeline.
2. Work exclusively on `main`. Do not create, use, or merge any other development branch.
3. Inspect exact current files on GitHub before editing; do not assume previous content or paths.
4. Keep the image definition declarative and modular. Do not recreate a custom EFI/UKI/boot-catalog generator.
5. Preserve failed workspaces, logs and candidate images. Never clean them without explicit permission.
6. Do not claim a build, test, validation or physical boot succeeded unless its output was actually observed.
7. Preserve the approved product contract: Wayland only; legacy compositor backend GLES2/EGL is the sole renderer; no software-renderer fallback; no GNOME/KDE/Xfce/X11/XWayland dependencies. GLES2/EGL validation is required for release.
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
- Direct UEFI USB boot of the exact checksum-verified ISO on the target Lenovo; Ventoy is an additional compatibility test, not the primary acceptance path.
- Hardware validation: visible legacy compositor backend GLES2/EGL desktop presentation, wallpaper, pointer/input, DRM/KMS and session lifecycle. This is a release requirement.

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


## Graphics architecture correction — 2026-11-29

The authoritative graphics decision is `docs/architecture/AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md` and its Italian companion. This handoff previously contained a stale OpenGL ES-only contract and contradicted the approved platform architecture. The corrected direction is:

- legacy compositor backend GLES2 renderer through EGL, backed by Fedora/Mesa, as the primary compositor renderer.
- No Pixman or other software-renderer fallback is planned for Roma 1.0.
- OpenGL ES code is transitional. Do not add features or require OpenGL ES loader/API support. Replace the complete OpenGL ES rendering path with the approved legacy compositor backend renderer integration, then remove OpenGL ES-only modules, dependencies, feature flags, shaders, build scripts, installer checks, diagnostics and stale documentation.
- Preserve Wayland, DRM/KMS output lifecycle, surface/window policy, wallpaper/media ownership, desktop item contracts, color policy and frame scheduling. Reimplement their rendering adapters against the new renderer; do not carry OpenGL ES resource abstractions forward merely by renaming them.
- Prefer legacy compositor backend-maintained EGL/GBM/DRM/session abstractions. Any adapter retained in AureaOS must cover a concrete gap in the pinned legacy compositor backend API and remain narrowly scoped.
- Migration order: map the current frame path and ownership; establish one GLES/EGL renderer per supported rendering device/output path; present a clear frame; render Wayland SHM surfaces; restore wallpaper and native desktop assets; restore color processing and optional optimizations; complete grouped validation of the legacy compositor backend GLES2/EGL path and remove stale migration notes.
- Do not claim migration complete until CI compilation/tests pass and the desktop is visibly presented on physical hardware. Do not run local builds/tests on the user's Fedora workstation until the agreed grouped verification.


## Current compositor graphics migration status — 2026-11-29

The GLES migration has begun on `main`, but is not complete:

- legacy compositor backend GLES2/EGL features are enabled in the compositor's DRM feature set; no Pixman renderer feature is enabled.
- `components/aurea-compositor/src/gles.rs` owns a legacy compositor backend GBM-backed EGL display, EGL context and GLES renderer.
- `server/gles_lifecycle.rs` initializes renderers per DRM node; startup and Udev hotplug/removal paths retain and release them.
- `WaylandState` now stores the GLES renderers.

**The active frame dispatcher now uses GLES.** `server/rendering.rs` renders pending outputs through `legacy compositor backendDrmOutput` and the per-device `GlesBackend`; legacy compositor backend owns the per-output swapchain and KMS submission. The legacy `ManagedDrmSurface` pools and VBlank retirement methods remain compiled for untransferred/recovered surfaces and teardown, so OpenGL ES is not yet removable.

The source-level video/rendering migration is now connected: the live dispatcher uses legacy compositor backend GLES presenters, wallpaper and native cursor elements are in the scene, and matching VBlank events complete KMS submissions. The remaining work is grouped Fedora build/test/CI verification and physical ISO validation; do not reopen the retired renderer path or add Pixman. Keep the immediate release scope on wallpaper, pointer, output lifecycle and physical scanout.

No local build, formatting, tests, ISO build or physical validation was run for the initial GLES foundation. Follow the agreed grouped verification workflow.


## Compositor migration progress — 2026-11-30

Added `components/aurea-compositor/src/drm/legacy compositor backend_output.rs` and registered it from `drm.rs`. The new adapter is built around legacy compositor backend `DrmCompositor<GbmAllocator, GbmFramebufferExporter, (), DrmDeviceFd>`. It uses EGL renderable DMA-BUF formats, same-node GBM allocation/export, legacy compositor backend plane/damage composition, explicit render-fence wait when requested, KMS queueing and VBlank completion.

**Still not active or complete:** the adapter only converts mapped Wayland toplevel/popup surfaces. Wallpaper, desktop items, panels, context menus, native shell artwork and the rest of the AureaOS scene are still rendered by the legacy OpenGL ES scene compositor. The live dispatcher still uses OpenGL ES direct scanout and OpenGL ES CPU-readback compatibility. The custom KMS presentation/framebuffer lifecycle and OpenGL ES DMA-BUF feedback/import path also remain active. Do not switch the live output path until the full scene adapter, output initialization, hotplug, mode transactions, session pause/resume and VBlank routing are migrated together.

Next: port all AureaOS-owned scene layers to legacy compositor backend GLES render elements (including wallpaper, desktop icons, panels, context menu and SHM/DMA-BUF surface handling); then make legacy compositor backend's output compositor the sole per-output KMS owner and route mode changes/hotplug/VBlank through it. After CI and physical output validation, remove the custom presentation managers, CPU upload/readback pools, OpenGL ES modules/dependencies/assets and stale OpenGL ES-only policy.

No build, formatting, tests, ISO build or hardware validation was run for this adapter.


## Compositor graphics migration progress — 2026-11-30 (continued)

Committed on `main`:

- `components/aurea-compositor/src/drm/legacy compositor backend_output.rs`: `render_wayland_surfaces` now reads the desktop fallback color from the immutable `RenderScene` snapshot (`scene.desktop().surface().background_color()`) rather than receiving a separate clear-color argument. The desktop snapshot is now the source of truth for the base color of this GLES frame. The conditional legacy compositor backend render-fence wait remains guarded by `needs_sync()` and explicitly consumes the wait result.
- `components/aurea-compositor/src/server/output_lifecycle.rs`: the no-output diagnostic now names GLES2/EGL rather than OpenGL ES as the required graphics direction.
- `docs/architecture/DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md` now explicitly marks its OpenGL ES sections as historical/legacy and records the actual GLES migration boundary.

**Important limits:** `legacy compositor backendDrmOutput` still renders only mapped Wayland toplevel/popup surface trees over the desktop fallback color. Wallpaper pixels/cache, desktop icons, native panels, context-menu artwork, and the rest of the AureaOS-owned scene are not yet represented as legacy compositor backend render elements. `server/rendering.rs` still dispatches to the legacy OpenGL ES scanout and CPU-readback backends; `ManagedDrmSurface` still owns the old OpenGL ES/CPU pools. OpenGL ES has not been removed and GLES is not yet presenting the live desktop.

**Next code task:** implement a first-party, ordered GLES scene-element adapter for desktop background/wallpaper and native desktop/shell visuals, preserving the existing immutable `RenderScene` contracts and per-output geometry. Then integrate Wayland surface elements in the same ordered scene, move per-output GBM/KMS ownership to legacy compositor backend, and only after the full lifecycle is wired replace the active OpenGL ES dispatcher. Keep this task exclusively on the video/rendering block.

No build, formatting, tests, CI, ISO build or hardware validation was run for this continuation.


## Documentation alignment and next rendering task — 2026-11-30

The README, roadmaps, ISO build strategy, technical reference boundaries, platform architecture, maintenance/audit ledger and desktop rendering pipeline have been aligned to the sole legacy compositor backend GLES2/EGL renderer; no Pixman fallback is planned. Historical OpenGL ES implementation notes are retained as inventory and must not be interpreted as the target architecture.

legacy compositor backend publicly provides `TextureBuffer` / `TextureRenderElement` for static accelerated textures and `MemoryRenderBuffer` for software-originated content; `GlesRenderer` implements memory import. Use these legacy compositor backend abstractions for wallpaper and native assets. Do not create a parallel AureaOS shader/texture/presentation stack. The wallpaper selection snapshot currently owns the compressed `WallpaperAsset`; decoded `WallpaperPixels` are owned by `WallpaperDecodeService` when ready, and the frame snapshot does not yet carry the decoded pixels. The next implementation must connect the decode result to a bounded per-renderer GLES texture cache without decoding or file I/O on the render thread, preserve Fill/Fit/Stretch/Center geometry and output scale/transform/clipping, and invalidate stale revisions safely. Then adapt desktop icons, panels and context menu to legacy compositor backend render elements, and only then replace the active OpenGL ES dispatcher and migrate DRM/KMS lifecycle.

Do not claim wallpaper or shell visuals are GLES-rendered until their render elements are actually consumed by `legacy compositor backendDrmOutput` and verified. No build/tests/CI/hardware validation were run for the documentation alignment.


## Native desktop startup correction — 2026-11-30

The artificial `aurea-welcome` Wayland demo client has been removed completely. Its standalone binary, hand-written painter/typography, SHM frame allocator, protocol handlers and child-process lifecycle were deleted. `aurea-desktop` no longer has a `--welcome-client` mode and `DesktopCompositorFactory` returns the native compositor service directly. The `AUREAOS_LIVE_MINIMAL` environment switch was removed from the systemd unit; there is no longer a developer-vs-Live Welcome toggle. The native compositor is the only desktop surface composition root. Do not recreate or reintroduce a fake desktop/window to make the screen look populated: render the real AureaOS desktop scene directly through the approved GLES2/EGL pipeline. Application windows remain ordinary independent Wayland clients.

The Wayland surface lifecycle, native DRM test procedure, Saturday boot acceptance test and audit ledger were updated. Old diagnostic captures mentioning Welcome are retained as historical evidence and must not be mistaken for the current runtime. No build, Cargo lockfile regeneration, tests, ISO build or hardware validation has been run for this removal. Continue exclusively with the native GLES video/rendering migration.


## Wallpaper CPU decode ownership — 2026-11-30

Committed on `main`:

- Added `desktop/wallpaper/runtime.rs` with a renderer-independent `WallpaperRuntime`. It owns the existing bounded `WallpaperDecodeService`, reconciles selected asset identity, polls without blocking, and retains completed RGBA8 pixels in `Arc<WallpaperPixels>`.
- Added the runtime to `AureaCompositor`; each immutable render snapshot now carries the ready decoded pixel buffer through `DesktopSnapshot` → `WallpaperSnapshot`. The compressed asset remains available as before.
- The runtime does not know about EGL/GLES/OpenGL ES/Pixman/DRM. This is the CPU-side ownership boundary required before creating one GPU texture per GLES renderer.

**Not yet complete:** the legacy compositor backend GLES output adapter does not consume these pixels yet; there is no GLES texture cache or wallpaper render element. The render loop also still needs an explicit worker-completion redraw signal so a decode finishing after the current frame is guaranteed to be displayed without waiting for unrelated input. Do not claim wallpaper presentation is active. Next implement the GLES texture import/cache and ordered wallpaper element, then wire completion-driven redraw scheduling.

No build, formatting, tests, CI, ISO build or hardware validation was run for these commits.


## GLES wallpaper texture adapter — 2026-11-30

Committed on `main`:

- Added `components/aurea-compositor/src/gles/wallpaper.rs`, registered under the feature-gated GLES module.
- The adapter imports the decoder's RGBA8 bytes through legacy compositor backend `TextureBuffer::from_memory` using `Fourcc::Abgr8888`. legacy compositor backend maps this format to GL RGBA/UNSIGNED_BYTE; do not swap channels.
- Added a renderer-local `GlesWallpaperTextureCache` keyed by SHA-256 of dimensions and pixel bytes. Each cache owns its own `TextureBuffer<GlesTexture>`; never share the texture across independent EGL contexts.
- Added construction of a legacy compositor backend `TextureRenderElement` using the existing `WallpaperLayout` and `WallpaperDrawGeometry`, preserving Fill/Fit/Stretch/Center crop and output scale.

**Still not connected to the live output:** `legacy compositor backendDrmOutput::render_wayland_surfaces` still submits only Wayland surface elements and clears to the desktop color. The new cache must be owned by the active legacy compositor backend output/renderer lifecycle, and its wallpaper element must be combined with Wayland elements in the correct bottom-to-top order. The live dispatcher remains OpenGL ES. Also check output transform and physical/logical sizing when wiring the element. No build, rustfmt, tests, CI, ISO or hardware validation was run.

legacy compositor backend references checked for this adapter: `TextureBuffer::from_memory`, `TextureRenderElement::from_texture_buffer`, GLES memory import and `Fourcc::Abgr8888` mapping to GL RGBA. See  and 
### legacy compositor backend GLES wallpaper enters the output scene — 2026-11-30

Committed on `main` (46ab907):

- `legacy compositor backendDrmOutput` now owns a renderer-local `GlesWallpaperTextureCache`.
- Each frame imports/reuses decoded `WallpaperSnapshot` pixels and creates a legacy compositor backend `TextureRenderElement` sized from the active DRM mode.
- The wallpaper element is inserted before mapped Wayland surface-tree elements, preserving the required bottom-to-top order. The current initial fit policy is Fill.
- The clear color remains the desktop fallback when no wallpaper pixels are ready.

**Historical note:** this early wallpaper adapter milestone was superseded by the current source path. `server/rendering.rs` now dispatches through `legacy compositor backendDrmOutput`; wallpaper is imported and submitted as a GLES render element. Compilation, CI, ISO boot and physical presentation remain unverified.

**Historical next-step note superseded:** native cursor and context-menu elements, legacy compositor backend output lifecycle and live dispatcher are now connected in source. Remaining work is grouped verification and the real Lenovo ISO boot; keep the immediate acceptance target to wallpaper plus moving pointer.


## Scope correction — video block only — 2026-11-30

The user explicitly confirmed that mouse, touchpad and cursor/input work already exists. Do not redo or expand input work. Do not work on context-menu artwork or other desktop features while the video block remains open.

The immediate work is exclusively the video pipeline:
1. Transfer each native DRM surface into legacy compositor backend `DrmCompositor` ownership without retaining competing custom KMS/framebuffer owners.
2. Store and drive one `legacy compositor backendDrmOutput` per physical output using the matching DRM/GBM/GLES renderer.
3. Route the matching DRM VBlank event to `legacy compositor backendDrmOutput::frame_submitted` and handle reset, mode changes, hotplug, session pause/resume and safe teardown.
4. Replace `server/rendering.rs` OpenGL ES dispatch with GLES scene rendering, including the existing wallpaper element and correct legacy compositor backend front-to-back element order.
5. Add completion-driven redraw for asynchronous wallpaper decode, then build/check/test the full GLES path and validate on physical hardware.

Do not claim the video block complete until the GLES presenter is active, the wallpaper is visible in the actual output frame, KMS lifecycle is connected, and build/test/hardware evidence is available. Cursor, mouse, touchpad, context menu, panels and other features are explicitly out of scope until the video block is completed and verified.
### DRM/GLES ownership audit — 30 November 2026

A focused source audit of the active main branch confirms the next migration boundary:

- DrmSurfaceManager::initialize in drm/surfaces/initialize.rs creates each DrmSurface and inserts it into ManagedDrmSurface.
- ManagedDrmSurface currently owns that surface together with DrmPresentationBackend, OpenGL ESDrmFramePool, GbmCpuFramebufferPool and CpuPresentationBackend. Its mode staging/rollback, VBlank completion, frame retirement and clear() teardown all directly depend on those legacy owners.
- legacy compositor backendDrmOutput::new requires ownership of the same non-cloneable DrmSurface, plus the matching logical legacy compositor backend Output, DRM node, GBM device, cursor size and GLES backend. It creates the DrmCompositor which must become the sole per-output swapchain/KMS presentation owner.
- server/output_lifecycle.rs currently initializes the surface manager before publishing/associating logical outputs. The migration must establish a deterministic output-ID → legacy compositor backend Output association before constructing each native presenter; it must not create a second surface for the same connector/CRTC.
- server/rendering.rs still routes pending frames through OpenGL ES direct scanout or OpenGL ES CPU-readback/GBM upload. It has no access to the GLES backend or a legacy compositor backend output presenter.
- The current event loop receives DRM device notifications, but the legacy surface manager consumes VBlank and retires old frame pools. The GLES path must route each matching CRTC VBlank to legacy compositor backendDrmOutput::frame_submitted(); without this, legacy compositor backend's swapchain buffers are not returned for reuse.
- Session pause/shutdown currently clears surfaces first and then drops GBM and OpenGL ES resources. Udev removal follows the same dependency ordering. The new presenter must be explicitly cleared/dropped before its GBM device and GLES renderer are released, while preserving failed teardown ownership.
- Mode changes must call the legacy compositor backend compositor's use_mode and keep the logical output registry transaction consistent. Do not retain the old DrmSurface::use_mode rollback as a second KMS owner.

**Safe implementation sequence (video block only):**

1. Add a dedicated per-device legacy compositor backend presenter manager keyed by OutputId, with explicit CRTC ownership and a single owner of each DrmSurface. Construct it only after logical output association and GLES/GBM initialization are available.
2. Migrate mode staging/rollback and output teardown to the presenter manager; preserve partial initialization and failed-clear retention.
3. Route DRM VBlank events to the matching presenter's frame_submitted(), and handle empty frames, render-fence synchronization and pending-frame backpressure.
4. Switch the pending-frame dispatcher to the GLES presenter and render the existing immutable scene snapshot (Wayland surfaces + wallpaper). Ensure wallpaper decode completion requests another frame.
5. Migrate pause/resume, hotplug, device removal and shutdown dependency order; only then delete the legacy manager and OpenGL ES/CPU frame ownership.
6. Run the agreed grouped compile/test/CI verification. Do not claim a working desktop until physical DRM/KMS output is observed.

Do not perform a partial handoff of DrmSurface while the old manager's methods still assume direct ownership. Do not temporarily create two DrmSurface instances for one connector/CRTC. Do not switch the live dispatcher before VBlank, mode-change and teardown ownership are migrated.

This audit is source inspection only. No code build, rustfmt, tests, CI, ISO build or physical hardware validation was run.


## DRM presenter integration audit — 2026-11-30

A follow-up source audit confirms the migration boundary is still not connected to the live event loop:

- `server/output_lifecycle.rs` initializes and retains `DrmSurfaceManager`, then validates enabled logical outputs against surfaces still owned by that manager. It does not construct `legacy compositor backendDrmOutput`.
- `DrmSurfaceManager::take_all_for_legacy compositor backend()` and `take_for_legacy compositor backend()` implement an idle-surface transfer, but no production call site invokes either method.
- `WaylandState` stores per-device `GlesBackend` instances and a per-output `legacy compositor backendOutputRegistry`; the active renderer is legacy compositor backend GLES/EGL.
- `server/rendering.rs` dispatches pending output frames through `legacy compositor backendDrmOutput`; legacy compositor backend owns swapchain allocation, KMS queueing and frame completion.
- `server/udev_events/device.rs` routes VBlank to legacy compositor backend first and uses the legacy surface-manager path only when the CRTC has not been handed to a legacy compositor backend presenter.
- `ManagedDrmSurface` and its initialization, rollback, VBlank and teardown methods still retain the legacy OpenGL ES/CPU presentation owners. Those must be removed only after the remaining fallback/recovery and cleanup paths are migrated.
- `ManagedDrmSurface` still owns the non-legacy compositor backend presentation backend, OpenGL ES frame pool, CPU/GBM pool and CPU presenter. Its mode transaction and teardown logic also depends on those owners.

**Implementation constraint:** do not call `take_all_for_legacy compositor backend()` as an isolated change. The transfer removes surfaces from the legacy manager; until a presenter registry, matching logical-output association, VBlank routing, modeset/rollback and failure-safe teardown all exist, doing so would orphan active outputs. Implement the new presenter registry and lifecycle as one coordinated migration, then switch the renderer dispatcher. Keep the old owner intact until the new path is fully wired.

This audit is source inspection only. No source code, build, formatting, tests, CI, ISO or hardware validation was performed for this audit.

## legacy compositor backend VBlank and surface-transfer follow-up — 2026-11-30

The next source pass located the exact legacy event path and confirmed why a
surface-only handoff is not yet safe:

- `server/udev_events/device.rs::handle_drm_event` routes every DRM VBlank
  through `DrmSurfaceManager::on_cpu_vblank`, then
  `DrmSurfaceManager::on_vblank`, and retires the released CPU/OpenGL ES
  framebuffer. There is currently no lookup or dispatch to a
  `legacy compositor backendDrmOutput` by CRTC.
- Both initial startup (`server/builder.rs`) and hotplug
  (`server/udev_events/device.rs::register_device_notifier`) use this same
  Calloop DRM notifier handler. The legacy compositor backend presenter must be integrated in
  this shared path, not only the initial-startup path.
- `DrmSurfaceManager::take_all_for_legacy compositor backend` preflights all outputs before
  transfer, but then removes their entries and CRTC ownership. The caller
  must retain the returned `DrmSurfaceTransfer` objects while constructing
  per-output presenters; an error during presenter construction needs a
  defined rollback/recovery path.
- The existing surface initializer still constructs the legacy OpenGL ES frame
  pool and CPU/GBM presentation objects for each output. These owners and
  their VBlank retirement code must be retired as part of the same migration.
- Session pause currently disables legacy surfaces, then clears GBM and
  OpenGL ES. A legacy compositor backend registry must instead reset/disable its presenters while
  DRM access is valid, retain/release EGL and GBM in the correct order, and
  reconstruct or restore presenters after activation.
- Hot-unplug currently releases legacy surface references before removing GLES,
  GBM and DRM device owners. The new presenter registry must be drained before
  those owners are removed.

Implementation order:
1. Add a per-output legacy compositor backend presenter registry with explicit DRM-node, logical
   output ID and CRTC association.
2. Make construction transactional: retain transfers until every presenter
   and logical output association succeeds; restore or safely clear KMS on
   failure without dropping a live CRTC owner.
3. Route the shared Calloop VBlank callback to the presenter for the matching
   node/CRTC and request the next frame only after completion.
4. Migrate mode changes, connector reconciliation, session pause/resume,
   hot-unplug and shutdown to that registry.
5. Only then remove the legacy frame pools, custom scanout presenters,
   OpenGL ES backend initialization/dispatch and OpenGL ES package/feature debt.

This follow-up is an audit and implementation-order record; it does not claim
that the presenter registry, VBlank migration, tests, CI, ISO or hardware
validation are complete.

## GLES scene-composition correction — 2026-11-30

A direct inspection of `drm/legacy compositor backend_output.rs` refines the wallpaper status:

- `legacy compositor backendDrmOutput::render_wayland_surfaces` already reads the immutable `RenderScene`, prepares the decoded desktop wallpaper through `GlesWallpaperTextureCache`, creates a `TextureRenderElement`, and submits it together with the Wayland surface elements to legacy compositor backend's `DrmCompositor::render_frame`.
- Therefore, the GLES output adapter's scene composition is not limited to a flat background color: the wallpaper element is implemented at the adapter boundary.
- This does **not** mean wallpaper is visible on a real display yet. The adapter still has no production constructor/caller, no per-output registry, and no VBlank event routing. The live dispatcher remains the legacy OpenGL ES path.
- The comment above `render_wayland_surfaces` should be read as describing the adapter's scene snapshot and future native scene additions; wallpaper preparation itself is already present. Do not duplicate or rewrite the wallpaper cache when wiring the presenter into the live path.
- The current adapter hard-codes `WallpaperFitMode::Fill`. Before calling this complete, verify whether the selected wallpaper fit mode is meant to come from the desktop snapshot; if so, carry that immutable setting through the snapshot rather than reading mutable global state during rendering.

The next implementation unit remains the transactional per-output presenter registry and shared CRTC/VBlank lifecycle. Keep the existing wallpaper adapter and connect it to that lifecycle; do not report wallpaper-on-screen until a real KMS frame is observed.

## Logical legacy compositor backend Output association — 2026-11-30

The exact logical-output lookup has now been located; the earlier audit's wording that association still needed to be discovered is superseded by this finding:

- `AureaCompositor::wayland_output(output_id)` in `compositor/output_publication.rs` returns a retained clone of the exact legacy compositor backend `Output` published for that physical `OutputId`. Its documentation explicitly requires DRM presenters to use this same object so Wayland surface membership, mode and identity remain aligned.
- Startup/hotplug currently calls `initialize_drm_surfaces` before `refresh_device_outputs` in `server/udev_events/device.rs::open_and_integrate`. Thus the native KMS surface exists first; the logical legacy compositor backend `Output` becomes available only after successful output reconciliation/publication.
- `DrmSurfaceManager::initialize` and `refresh_device_outputs` independently rediscover connectors, but both derive IDs from the same DRM connector identity. A future presenter-construction phase must validate that every transferred surface ID has a published legacy compositor backend Output and that the output is enabled before consuming the surface.
- This gives a concrete integration point: after successful `refresh_device_outputs`, perform a transactional per-device presenter construction using `wayland_output(id)`, the device's GBM allocation device, and its GLES renderer. Do not attempt construction inside `initialize_outputs` before Wayland output publication.
- Hotplug reconciliation can add, update or remove IDs without replacing the whole DRM device. Presenter reconciliation must therefore compare the manager's owned IDs against the new logical output set, preserve presenters for retained IDs where safe, and remove presenters for disconnected/disabled outputs only after KMS teardown succeeds.

No presenter was constructed or transferred in this inspection. The legacy manager remains the sole live KMS owner and the active rendering dispatcher remains OpenGL ES. The missing safety primitive is still failure-safe transfer/recovery for the non-cloneable `DrmSurface`: the current bulk transfer removes ownership from `DrmSurfaceManager`, while `legacy compositor backendDrmOutput::new` can fail. Implement an explicit recovery/disable transaction before wiring this into startup or hotplug.


## legacy compositor backend constructor ownership contract — 2026-11-30

The legacy compositor backend source for `DrmCompositor::new` resolves an important
handoff detail:

- Its signature consumes `DrmSurface` and returns `FrameResult<Self, A, F>`.
  The error type is `FrameError<A, B, F>`; it contains the initialization
  failure but does **not** return the consumed surface.
- The constructor wraps the surface in `Arc` internally and may fail while
  querying the DRM driver, claiming/testing the primary plane, or creating
  the swapchain. A caller cannot recover the original `DrmSurface` from the
  returned error.
- Therefore the existing `DrmSurfaceRecovery` metadata is not enough to
  restore ownership by putting the same Rust value back. Recovery must recreate
  a fresh legacy compositor backend `DrmSurface` from the owning `DrmDevice` using the retained
  CRTC, connector and mode, then rebuild the legacy owner (or, preferably,
  complete a safe KMS disable and keep the device resources retained if that
  recreation fails).
- Do not implement rollback by trying to clone the surface or by creating a
  second surface on the same CRTC before the first has been released. The
  transfer transaction must explicitly model the consumed-surface failure
  branch and preserve the GBM/GLES/DRM dependencies until recovery or disable
  has been confirmed.
- The legacy compositor backend API also confirms that `frame_submitted()` must only be
  called after the VBlank corresponding to a successful `queue_frame()`; it
  advances the internal swapchain and can submit a queued successor. CRTC
  matching and the pending-frame guard are therefore correctness requirements,
  not optional optimizations.

This is an API-contract finding based on legacy compositor backend source documentation,
not a runtime test. It supersedes the earlier assumption that the original
surface could be retained from a `DrmCompositor::new` error value.

## 2026-11-30 — Atomic batch transfer hardening

- Updated `DrmSurfaceManager::take_all_for_legacy compositor backend()` so every output is preflighted before ownership changes.
- After successful preflight, the manager now drains the complete surface map with one `mem::take`, clears the matching CRTC-owner map, and constructs transfer records without further fallible lookups.
- This closes the partial-batch-removal window caused by calling the individually fallible `take_for_legacy compositor backend()` repeatedly after the initial preflight.
- The change does not yet construct `legacy compositor backendDrmOutput` instances, recover a consumed surface after `DrmCompositor::new` fails, or route VBlank events to legacy compositor backend. Those remain mandatory before switching the live dispatcher away from the legacy owner.
- Commit: `a8e6a9f12195a5cd0c24cc3841cf93f0263a1ad1`.
- Validation: GitHub returned no status checks or workflow runs for this commit at inspection time. No local Cargo build/test was available in this session; do not treat the change as verified.

## 2026-11-30 — Failed legacy compositor backend constructor recovery primitive

- Added `DrmSurfaceManager::restore_after_failed_legacy compositor backend_handoff()`.
- It checks output/CRTC ownership conflicts, asks the still-active owning `DrmDevice` to recreate the consumed KMS surface from the retained CRTC/connector/mode, then rebuilds empty legacy presentation bookkeeping and restores manager ownership.
- This addresses the constructor ownership contract: `DrmCompositor::new` consumes `DrmSurface` and does not return it on failure.
- The primitive is not yet called by production presenter construction because the production per-output presenter registry and transactional constructor loop are not wired yet.
- A failed recreation is returned as an error; callers must retain the DRM device, GBM device and notifier rather than dropping dependencies while KMS ownership is uncertain.
- Commit: `86fc35736ab17f76545e893b39e31e1ef429a1a9`.
- Validation: not compiled or hardware-tested in this session; check GitHub Actions before considering it verified.

## 2026-11-30 — Per-output legacy compositor backend presenter registry and VBlank routing

- Added `drm/output_registry.rs` with exclusive `OutputId -> legacy compositor backendDrmOutput` ownership.
- Registration rejects duplicate output IDs and duplicate CRTC ownership.
- VBlank completion is routed by the event's CRTC and advances only the matching presenter; unrelated VBlank events do not advance a swapchain.
- Added the registry to `WaylandState` and initialized it in the server builder.
- The DRM notifier now checks the legacy compositor backend registry before falling through to legacy CPU/OpenGL ES frame retirement. This preserves the legacy path for outputs not yet handed off.
- This is the runtime ownership/routing foundation only. No production presenter construction or insertion exists yet; the registry is therefore empty until the transactional startup/hotplug handoff is implemented. Session pause, hot-unplug, modeset and shutdown still require coordinated legacy compositor backend teardown before legacy owners can be removed.
- Commits: `41fa25ea05557dba90577a9399389814273a26b2`, `d562c5f71f27e80d4088c4eb7238eb32cdd17d17`, `a2fc211737225253f5f22478eeb00ea400310738`, `1349dacda3c5ebe24369cb774d285472223db3f2`.
- Validation: GitHub Actions/status checks have not yet been confirmed for these commits; no local build or hardware test was run in this session.

## 2026-11-30 — legacy compositor backend GLES presenter construction and frame dispatch

- Added `server/legacy compositor backend_output_lifecycle.rs`: after logical Wayland output publication, each DRM output transfers its idle `DrmSurface` to a legacy compositor backend `DrmCompositor` using the matching published Wayland `Output`, same-node GBM device, and initialized GLES2/EGL backend.
- Construction is per-output. If `DrmCompositor::new` fails after consuming the non-cloneable surface, the caller recreates the original CRTC/connector/mode surface through `restore_after_failed_legacy compositor backend_handoff`.
- Startup and hotplug now invoke presenter construction after their logical outputs are published.
- `server/rendering.rs` now dispatches pending frames for registered legacy compositor backend outputs through AureaOS `RenderTarget` and `RenderScene`, using the retained GLES renderer. legacy compositor backend owns rendering-to-swapchain, framebuffer export, KMS queueing and VBlank completion.
- VBlank events are routed to the matching presenter by CRTC. Presenter registry entries are removed on output/device removal, reset on connector reinitialization, and cleared on session pause. Session activation rebuilds KMS outputs and the hotplug publication path reconstructs their presenters.
- The legacy OpenGL ES renderer remains in the file for outputs that have not completed the legacy compositor backend handoff. This is an intermediate migration state, not the final GLES-only architecture.
- Remaining work before claiming the video block complete: validate legacy compositor backend surface teardown semantics under VT pause/hot-unplug; migrate output mode changes to legacy compositor backend's `use_mode` transaction with retained native timings; ensure wallpaper fit mode and full desktop-owned render elements are preserved; remove legacy OpenGL ES/CPU scanout code and dependencies; run CI and hardware tests.
- Commits in this phase: `76d961f58b4de4a8f0c887257666285ac1dd30c3`, `618a9c3897cca8eb94c7e221938865b4bda1e3c7`, `20e2adcbde01526b5de831fd062d435daec98c3c`, `43e03d16923f4adcf3bef852f1410ff4f5026f5d`, `23d8e458f62830124825519cf97dbc29d3999c1c`, `091e37d6e66865f78aa4b46aaedb2b18ec68cc27`, `585c17a0a9780aa238bc26db61364f0385cae68c`, `5861468b6581519a3c87114b7ef76d69cb865847`, `e85d29e24fe5953558acb7f9d8ab966972d07d7c`.
- Validation: no GitHub Actions workflow run or commit status was returned for the latest commit at inspection time. No local compilation or physical DRM hardware test was available in this session. Do not mark this phase green yet.


## Live legacy compositor backend presenter integration — verified source state, 2026-11-30

This section supersedes earlier statements in this handoff that the presenter
registry or production presenter construction had not yet been wired.

A fresh inspection of `main` confirms:

- `server/legacy compositor backend_output_lifecycle.rs::initialize_device_outputs` is a
  production call path. It resolves the exact published Wayland `Output`,
  obtains the same-node GLES backend, transfers the existing non-cloneable
  `DrmSurface`, constructs `legacy compositor backendDrmOutput`, and registers it in
  `legacy compositor backendOutputRegistry`.
- Startup in `server/builder.rs` invokes this lifecycle after Wayland output
  publication. Hotplug/output refresh also invokes it through the shared
  device/output lifecycle.
- `server/rendering.rs` dispatches frames to registered legacy compositor backend presenters.
  The presenter owns its swapchain, GBM framebuffer allocation/export, plane
  selection, KMS queueing and frame completion.
- `server/udev_events/device.rs::handle_drm_event` routes VBlank to the
  legacy compositor backend registry first. The separate `owns_crtc` guard prevents an idle
  legacy compositor backend-owned CRTC from falling through to legacy CPU/OpenGL ES retirement.
- Failed presenter construction recreates the consumed KMS surface through
  the still-active `DrmDevice` and restores legacy bookkeeping.

The migration is nevertheless incomplete:

- `ManagedDrmSurface` still contains `DrmPresentationBackend`,
  `OpenGL ESDrmFramePool`, `GbmCpuFramebufferPool` and
  `CpuPresentationBackend`. Their mode staging, VBlank completion,
  retirement and teardown paths remain compiled and active for outputs that
  have not transferred.
- `server/builder.rs`, `server/state.rs` and session activation still
  initialize/store OpenGL ES backends. The activation path rebuilds OpenGL ES
  before restoring DRM surfaces and GLES presenters.
- Mode changes, session pause/resume, connector refresh, failed teardown and
  device removal must be audited as one ownership lifecycle before removing
  the legacy managers or OpenGL ES dependencies. Do not remove a legacy owner
  merely because a presenter exists for some outputs.
- The GLES presenter adapter currently composes its supported scene elements;
  do not assume every AureaOS-owned shell layer or wallpaper-fit preference is
  fully represented without inspecting the current snapshot/render-element
  path.

### Next implementation sequence

1. Trace and migrate output mode changes to legacy compositor backend presenter's native timing
   and modeset transaction. Keep logical output state and native KMS state
   consistent, including rollback and multi-output changes.
2. Make session pause and shutdown disable legacy compositor backend presenters while DRM
   access is valid, and retain their resources if disabling fails.
3. Make resume and connector refresh reconstruct/reconcile presenters without
   reinitializing OpenGL ES as a prerequisite for GLES.
4. Make hot-unplug drain presenter ownership before releasing GLES, GBM and
   DRM resources; preserve safe failure behavior.
5. Once every output lifecycle is legacy compositor backend-owned, remove legacy CPU/OpenGL ES
   presentation pools and dispatch, then remove OpenGL ES state, initialization,
   dependencies, features, shaders, CI checks and stale documentation.
6. Keep grouped validation in GitHub Actions. Physical DRM/KMS output and
   VT/hotplug behavior still require hardware validation; CI green alone does
   not establish that.

### CI evidence

GitHub Actions run
[46378451673](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/46378451673)
for commit `77d57517e411afee9c6b83af4cde384422b79956` completed successfully
on 2026-11-30. Rust formatting, Fedora 45 workspace build/tests, native media
and desktop compatibility, and the Rust dependency security audit all passed.
The workflow still includes OpenGL ES-specific build/test steps, so this green
run validates the current transitional codebase; it does not prove OpenGL ES
removal or physical display operation.


## Current legacy compositor backend GLES presenter ownership — 2026-11-30

The runtime event path has since been migrated beyond the earlier surface-only
handoff assessment. The current `server/udev_events/device.rs::handle_drm_event`
first dispatches VBlank to `legacy compositor backendOutputRegistry::on_vblank`. If that registry
owns the CRTC, the event is consumed there (including the case where no frame
completion is reported). The legacy `DrmSurfaceManager` VBlank path is reached
only for a CRTC not owned by a legacy compositor backend presenter.

The legacy manager is nevertheless still compiled and reachable. It retains
`OpenGL ESDrmFramePool`, the legacy GPU presentation coordinator, and a separate
CPU/GBM presentation path. It is also used to preserve KMS surface ownership
when presenter construction fails, during staged mode rollback, and during
device teardown. Its presence is not evidence that OpenGL ES is an active renderer:
the active presenter is legacy compositor backend GLES/EGL. However, the remaining legacy pool
and coordinator still contain OpenGL ES-specific types and ownership semantics,
so they cannot simply be renamed or deleted without replacing their KMS
disable, pending-pageflip, rollback, and failure-retention behavior.

Next migration work must remove the legacy fallback as a coordinated unit:
- Make legacy compositor backend presenter creation and rollback the sole runtime output
  presentation lifecycle, with explicit recovery for a consumed
  `DrmSurface` when construction fails.
- Keep DRM surface recovery metadata separate from renderer-owned frame pools.
- Replace legacy staged-mode and VBlank fallback with the legacy compositor backend presenter's
  actual modeset/pageflip lifecycle before removing the old manager methods.
- Preserve the existing rule that failed KMS disable retains the presenter,
  GBM, GLES and DRM owners; never drop scanout buffers merely to simplify
  cleanup.
- Once no production call site needs the legacy manager, remove its OpenGL ES
  frame pool, CPU presentation fallback, coordinator and their direct
  dependencies. Then audit Cargo features, tests and lockfile.

Do not claim OpenGL ES removal is complete until those source modules, dependencies
and stale references have actually been removed and the grouped CI matrix passes.

## GLES linux-dmabuf feedback — current state (2026-11-30)

The earlier blocker text below this heading was superseded by the GLES lifecycle
migration and must not be used as the current architecture description.

Verified current implementation:
- `server/gles_lifecycle.rs::refresh_gles_dmabuf_feedback` collects the
  `dmabuf_formats()` from active `GlesBackend` instances and intersects the
  sets before publishing feedback.
- `AureaCompositor::initialize_dmabuf_global` stores the GLES-derived
  `FormatSet`, feedback object and main DRM device identity. It does not own
  OpenGL ES logical devices.
- The GLES lifecycle refreshes feedback after renderer initialization; inspect
  the device removal and session restore call sites before changing lifecycle
  behavior.
- SHM remains available through the compositor's mandatory wl_shm formats.

This closes the earlier claim that the linux-dmabuf global is still backed by
OpenGL ES devices. It does not by itself prove every advertised modifier can be
imported and rendered on every driver. The next verification must trace
`GlesBackend::dmabuf_formats()` to EGL import capabilities and legacy compositor backend's actual
GLES DMA-BUF import path, and confirm the feedback set excludes unsupported
modifier combinations. Do not invent EGL APIs or duplicate legacy compositor backend's importer.

The old `OpenGL ESBackend::has_pending_render_resource_work` note is also stale:
the current runtime uses GLES backends and legacy compositor backend presenters. Verify where
wallpaper decode and native cursor upload pending work is polled before
removing any remaining OpenGL ES module; preserve asynchronous first-frame
warmup behavior.


## legacy compositor backend connector-refresh teardown hardening — 2026-11-30

A source audit of the live connector-refresh path found an ownership hazard:
`initialize_drm_surfaces` removed a device's legacy compositor backend presenters directly
before rebuilding native KMS surfaces. Unlike confirmed physical hot-unplug,
a connector/mode refresh occurs while the DRM device is still active; dropping
a presenter without first disabling its KMS plane could release GBM buffers
that scanout may still reference. The refresh error path also removed logical
outputs unconditionally, which could indirectly drop a presenter after a
failed disable.

Changes committed to `main`:

- Added `legacy compositor backendOutputRegistry::disable_device(device_id)`. It attempts to
  disable every presenter owned by that DRM device and reports aggregated
  failures while retaining all registry entries.
- `initialize_drm_surfaces` now requires successful per-device presenter
  disable before removing presenter ownership or clearing/recreating legacy
  surface state.
- A failed connector refresh no longer calls `remove_device_outputs`; it
  preserves existing presenter/output ownership rather than risking a drop
  after a failed KMS disable.
- Commits: `1d190ac099a3e2ecdfbf61a6ab7f8be16e2b7a08`,
  `945bca67e66ae2baa9d02752ea3ebbb9b3202159`.

Validation policy for this work pass: do not trigger GitHub Actions for each
small source edit. Accumulate the related legacy compositor backend output-lifecycle changes,
then run the workspace formatting/build/tests and inspect the complete CI
matrix together. These two commits have not yet been compiled or tested.
Physical connector refresh, VT switching and KMS buffer lifetime still require
hardware validation.

Next: continue the legacy compositor backend output lifecycle audit, especially the interaction
between session resume, output mode changes and the per-output presenter
registry. Preserve presenter/GBM/GLES/DRM ownership whenever a KMS disable or
rollback operation fails.


## Per-device rollback and session-restore ownership hardening — 2026-11-30

The first connector-refresh fix exposed two adjacent paths that could also
withdraw outputs after a partial legacy compositor backend handoff:

- `open_and_integrate` may successfully register presenters for earlier
  outputs and then fail while constructing a later output. Its rollback now
  disables every presenter for that DRM device before removing logical outputs
  or releasing GLES/GBM/DRM resources. If disabling fails, the function returns
  while retaining the complete dependency set.
- Session activation and deferred connector-refresh failure previously called
  `remove_device_outputs` directly. They now use
  `withdraw_outputs_after_disable`, which removes logical outputs only after
  all legacy compositor backend presenters on that device have successfully disabled. A failed
  disable keeps the presenter registry and logs the retained ownership.

Commits:
- `035fdbd193c26aee62669baf1ddd44d406a2338`
- `b502b408d7d3063e8135aa265cafb61399a8b711`

No per-edit GitHub Actions run was requested or triggered. These related
lifecycle edits are intentionally being accumulated for one grouped
format/build/test pass. Runtime VT resume, partial presenter construction,
connector refresh and physical KMS teardown still require hardware validation.


## GLES/EGL renderer lifetime across VT pause and resume — 2026-11-30

A further session-lifecycle trace found that the legacy compositor backend presenters were
disabled and cleared on VT pause, but the per-device `GlesBackend` objects
were not. Each backend retains a GBM device clone and EGL/GLES renderer state.
The resume path also rebuilt GBM and OpenGL ES but did not explicitly recreate
GLES before attempting to construct legacy compositor backend presenters. This could leave a
stale EGL context after VT activation or prevent presenter reconstruction.

Changes committed to `main`:

- After all legacy compositor backend presenters and legacy KMS surfaces are successfully
  disabled, the pause path now drops `gles_backends` before clearing the
  shared GBM device manager. It then refreshes GLES DMA-BUF feedback.
- Session activation now initializes a fresh GLES backend for each retained
  DRM node after GBM restoration and before recreating KMS surfaces and
  legacy compositor backend presenters. GLES DMA-BUF feedback is refreshed after the renderer
  initialization pass.
- Normal event-loop shutdown now drops GLES renderers after KMS teardown and
  before releasing GBM devices.
- Commits:
  `efe9923bb9387ae1bd68c784ed55c8da3bdc3422`,
  `dcaadf1a98024dfabaa9595e342e333cd5e36da1`,
  `4fd5722acad1f5e91c370eb06ffb7e1be942999b`.

These edits are grouped with the preceding presenter teardown changes for the
next validation pass. No GitHub Actions run was triggered for each individual
edit. VT pause/resume and EGL reinitialization still need real-device testing.


## Immutable wallpaper fit policy in the GLES scene — 2026-11-30

The GLES wallpaper adapter previously hard-coded `WallpaperFitMode::Fill`,
even though the layout engine already supports Fill, Fit, Stretch and Center.
The desktop snapshot did not carry a fit preference, so the renderer could not
respect a user-selected policy without consulting mutable state.

Committed on `main`:

- `WallpaperManager` now owns a `WallpaperFitMode`, defaulting to Fill, and
  exposes a setter/getter independently of the selected image asset.
- `WallpaperSnapshot` captures the fit policy alongside the asset and decoded
  pixel reference. A render frame therefore observes one immutable selection,
  fit policy and pixel set.
- `legacy compositor backendDrmOutput` now passes the snapshot's fit policy to the existing
  legacy compositor backend texture element geometry rather than forcing Fill.
- Added unit coverage for the default policy and for policy changes being
  captured by snapshots without mutating already-created snapshots.
- Commits: `0f2006807e853c5e1108a637aed4638818dff60c`,
  `d9bd719d92e11b239d96cc19af328c17d67fc1ce`,
  `b635f0ca34a32d076cd4d34c53acbe46d4bce63b`.

No build, formatting, test or CI run was triggered for these individual edits.
The wallpaper fit policy is now carried to the GLES render element, but
physical on-screen validation remains part of the grouped graphics validation.


## Native mode resolution with duplicate logical timings — 2026-11-30

The per-output GLES presenter maps the immutable logical `OutputMode` back
to the connector's retained native DRM timings. The public output model
intentionally de-duplicates logical modes, so two native timings can share the
same dimensions and rounded refresh value.

The previous `ensure_mode` implementation rejected every multi-match before
checking whether the active KMS timing was already one of those matches. This
could prevent an output from rendering at its already-active mode on monitors
that advertise equivalent timings.

Committed `943b6d35a3de8c8f4421f32a64e6ef2f5f3d5726`:

- Resolve the current native KMS mode first.
- If the requested logical mode describes that exact active timing, keep it
  without staging an unnecessary modeset.
- Continue rejecting ambiguous alternatives when an actual native timing
  change is required; do not guess which refresh timing the user intended.
- Keep the existing pending-frame guard and staged-mode rollback behavior.

No CI/build/test was triggered. Grouped validation remains pending.


## Native pointer fallback in the GLES scene — 2026-11-30

The live GLES presenter consumed client-provided Wayland cursor surfaces, but
the compositor-owned named cursor path was still rendered only by the legacy
OpenGL ES surface compositor. This meant a desktop using the default named arrow
could lose its pointer during the GLES migration.

Committed on `main`:

- Added `gles/native_cursor.rs`, which uploads the existing AureaOS high-
  contrast RGBA arrow into a renderer-local legacy compositor backend `TextureBuffer`.
- The GLES output presenter inserts a `Kind::Cursor` texture element at the
  top of the front-to-back render stack for named cursor states.
- Cursor hotspot, native pointer position, user enlargement and per-output
  scale/origin are resolved without file I/O or GPU work in the geometry helper.
  multi-monitor output-local coordinates.
- Commits:
  `4d58b3924118a48b3eba446d971addb87ec22ab3`,
  `b139b65a254cbcccb749798fd2ea46d4276a14de`,
  `99f4a79531b5809ca4dcad0f903216492c8ad4a8`,
  `d4a1b257e82f7976dce4ca9b6d81ef846f0cc993`.

**Known migration boundary:** this is the static high-contrast fallback arrow,
not the complete Light/Dark Xcursor theme and animation implementation. Until
the Xcursor decode/cache is moved to a renderer-independent CPU asset service
and GLES-local texture cache, every named cursor currently uses the fallback
arrow. Client-provided cursor surfaces continue through legacy compositor backend's Wayland
surface render elements. Do not remove the legacy OpenGL ES cursor cache until
the full theme path has been migrated.

No build, formatting, test or CI run was triggered for these related edits.


## Shared Xcursor decoding and native GLES context-menu artwork — 2026-11-30

The bounds-checked Xcursor parser was moved from the OpenGL ES module into
`input/xcursor_file.rs`. OpenGL ES now consumes the shared input asset decoder;
the format parser is no longer owned by a graphics backend. This is the
foundation for bringing the existing Light/Dark Xcursor themes, per-frame
hotspots and animation metadata to GLES without duplicating file-format code.

The native desktop context menu was also connected to the legacy compositor backend GLES output
adapter:

- Resolve the existing Light/Dark pre-rasterized context-menu asset through
  `desktop_context_menu_asset`.
- Load and validate its RGBA8 snapshot once per output presenter, then upload
  it through the renderer-local `GlesDesktopArtworkCache`.
- Convert the shared `DesktopContextMenuLayout` bounds from global logical
  coordinates to output-local physical geometry, reusing the compositor's
  integer/fractional scale and output transform helpers.
- Insert the menu above mapped application surfaces and below the native
  pointer. Missing artwork remains non-fatal and does not add filesystem I/O
  to subsequent frames.
- Added geometry tests for native scale, 2x HiDPI and a secondary monitor.

Commits:
- `e6efdc51070ebd0f67057100057b5ad87c894d4c` — shared parser extraction
- `20f12846231bbec3c383ac6555b77016fb026572` — input module registration
- `5c4122c1908e80c97d3f83bcb87e9fb5924c6993` — remove OpenGL ES-local module
- `e27d36e58775a0c39b1a09d0755e4c51df2e52e3` — OpenGL ES shared decoder import
- `0f7aabef8f38ca46dfbda82a1d81c8d166e58190` — remove duplicate parser
- `6937ee28e335b3bde99a7d6491b666b545460d5b` — GLES context-menu integration
- `2e822b91a9211273782a21d8657ddaf2a5ccc1c4` — geometry tests

No build, rustfmt, test or GitHub Actions run was triggered for these edits.
The GLES context-menu path is source-integrated only; the generated RGBA
artwork must exist in the configured Human Interfaces root for it to be
visible. The active server dispatcher still needs a separate migration audit
before claiming that this GLES presenter is the runtime path. Context-menu
command dispatch and visual inspection on hardware remain outstanding.


## GLES desktop selection and context-menu overlay completion — 2026-11-30

The selected-item state was already carried into per-output desktop geometry,
but the GLES scene did not consume it. The native GLES desktop artwork pass now
creates a small 64x64 premultiplied-alpha blue outline for selected entries,
uploads it once into the renderer-local artwork cache, and draws it immediately
behind the corresponding icon. The generated highlight does not require an
transparent center and premultiplied-alpha invariant.

The same output adapter now renders the shared native context-menu artwork
above application surfaces and below the pointer, using global-logical layout
bounds transformed into each output's local physical coordinates. Integer and
fractional scale and output transform handling reuse the shared geometry path.
The menu artwork is loaded once per presenter from the configured Human
Interfaces asset root; missing generated assets are non-fatal.

Commits:
- `f6ff20f10476b9cd77ee887afacaf3bda7382b79` — GLES selection outline
- `f86a754eb18c7b6ee3f524922f21c3b5d31aef99` — selection pixel test
- `9ff7fc5664382fe30015f7db2b505dda70517471` — rendering pipeline documentation

No build, rustfmt, test or GitHub Actions run was triggered. The outline and
menu are integrated into the legacy compositor backend GLES render-element list at source level;
their appearance, alpha blending, z-order and clipping still require grouped
runtime validation. Selection interaction remains a semantic state update;
double-click activation and file/application operations are not implemented.


### Renderer decoupling update — 2026-11-30
- Added `components/aurea-compositor/src/drm/gpu_frame_resource.rs` and registered it in `drm.rs`. The frame-resource types and registry have been extracted from the OpenGL ES namespace into DRM/GPU-neutral ownership code.
- `drm/frame_coordinator.rs` and `drm/presentation_backend.rs` now refer to the extracted identifiers.
- External ownership terminology replaced OpenGL ES foreign-queue terminology in the extracted lifecycle and coordinator. This is a naming/namespace extraction only: the legacy lifecycle still needs a correctness review before it can be considered the GLES synchronization implementation.
- Confirmed `render::dmabuf_layout` is publicly declared by `src/render.rs`; the renderer-neutral DMA-BUF layout import in `surface_tree.rs` therefore has a valid module path.
- The active GLES path is `legacy compositor backendDrmOutput` with legacy compositor backend `DrmCompositor`, GBM allocator/exporter and EGL/GLES renderer. The separate `drm/scanout_renderer.rs` remains OpenGL ES-specific legacy code and has no discovered runtime construction call in the current search; verify all references before deleting it.
- `ManagedDrmSurface` still owns `OpenGL ESDrmFramePool`, the legacy presentation backend and CPU pool. These owners and their mode/VBlank/teardown paths remain to be removed or migrated before deleting `src/OpenGL ES/`.
- No compilation, tests, rustfmt or CI were run during this extraction block. Do not treat the migration as complete or green.


## Authoritative GLES-only decision and DMA-BUF audit — 2026-11-30

The product owner's current decision supersedes older migration wording in historical progress notes: **OpenGL ES through EGL is the only hardware renderer. OpenGL ES is not to remain as a fallback, compatibility mode, or future option.** Preserve historical notes as a record of what existed, not as current implementation status.

Verified on `main`:
- `RenderScene::render_elements` uses legacy compositor backend's `render_elements_from_surface_tree`; the active legacy compositor backend renderer implements `ImportAll`, so normal Wayland surface-tree import is delegated to legacy compositor backend GLES.
- `server/gles_lifecycle.rs` computes linux-dmabuf feedback by intersecting `GlesBackend::dmabuf_formats()` from all active EGL renderers before publishing it.
- `components/aurea-compositor/src/render/dmabuf_layout.rs` is renderer-neutral metadata and is no longer a OpenGL ES-owned type.
- DMA-BUF layout tests now live at `tests/unit/dmabuf_layout.rs` and are registered under the DRM feature.
- OpenGL ES-only unit-test registrations have been removed from `tests/unit.rs`.

Important boundary:
- The renderer-neutral DMA-BUF snapshot/retention code in `render/surface_tree.rs` is not proof of a completed explicit GLES import/synchronization pipeline. The regular legacy compositor backend surface-tree render path is the current supported import path. Do not invent a parallel EGL importer unless a concrete legacy compositor backend limitation is demonstrated.
- The legacy frame coordinator still models foreign queue ownership and must not be reused as-is for GLES. Determine the real EGL native-fence / DMA-BUF sync-file / KMS completion contract from legacy compositor backend APIs before replacing it.
- No Pixman renderer feature or fallback is part of the current Cargo feature set or Roma 1.0 product contract. The per-device `GlesBackend` initializes the sole supported legacy compositor backend GLES2/EGL renderer.
- No build, test, formatting, CI, ISO build or hardware validation was run for this block.


## 30 November 2026 — Current renderer and migration handoff correction

The current `main` source has been rechecked. Treat these as the present facts, superseding older handoff statements that say the live dispatcher is OpenGL ES or that the GLES output adapter is inactive:

- `components/aurea-compositor/Cargo.toml` enables legacy compositor backend `backend_egl` and `renderer_gl` through the GLES/DRM features. It does not enable `renderer_pixman`.
- `server/rendering.rs` dispatches pending output frames through `legacy compositor backendDrmOutput` and the per-device legacy compositor backend GLES renderer.
- `server/udev_events/device.rs` routes VBlank events exclusively to the legacy compositor backend presenter registry. The retired CPU/GBM fallback no longer receives VBlank events.
- The GLES output adapter currently includes decoded wallpaper, mapped Wayland surfaces, context menu, selection outline and native cursor elements. Desktop icon artwork and display-color processing remain to be checked/completed.
- `src/OpenGL ES/` still exists as a large, unregistered implementation tree. It is not the active output dispatcher, but must be removed in a controlled cleanup after checking all tests, docs and any generic helpers that were extracted from it. Do not restore or extend it.
- `DrmOutputFrameCoordinator` and `GpuFrameResourceRegistry` are still referenced by `drm/presentation_backend.rs`, which is part of the legacy CPU/GBM presentation machinery. They cannot be deleted independently without first removing or redesigning that path.
- `ManagedDrmSurface` still stages/restores KMS modes and owns CPU/GBM lifecycle resources before handoff. Preserve these responsibilities until legacy compositor backend ownership covers initialization failure, modeset rollback, refresh/hotplug, VT pause/resume, teardown and unplug.
- `HARDWARE-REQUIREMENTS.md` specifies GLES2/EGL, GBM and DRM/KMS as the sole renderer path. No Pixman fallback is planned. Installer preflight does not certify physical graphics support.

Recent documentation commits:
- `14ad225` hardware policy aligned with GLES2/EGL.
- `20b9dba` installer preflight made consistent with architecture.
- `0189b92` development log status corrected.
- `3755bc8` rendering pipeline status corrected.

No build, formatting, test, CI, ISO or physical-display validation has been run for this block. Continue source/call-site audit and remove dead OpenGL ES code only after establishing that no generic functionality is still required.

## Authoritative video-pipeline status correction — 2026-11-30

A fresh inspection of the current `main` source supersedes the older audit notes above wherever they describe the presenter registry, live dispatcher or wallpaper redraw as missing:

- `server/legacy compositor backend_output_lifecycle.rs::initialize_device_outputs` is called after logical output publication from both initial startup (`server/builder.rs`) and hotplug reconciliation (`server/udev_events/outputs.rs`). It transfers each existing `DrmSurface` from the legacy manager, constructs one `legacy compositor backendDrmOutput` with the exact published Wayland `Output` and same-node GLES backend, and registers it in `legacy compositor backendOutputRegistry`.
- Constructor failure is handled by recreating the consumed KMS surface from retained CRTC/connector/mode recovery metadata and restoring the legacy manager entry. Registration failure follows the same recovery route.
- `server/rendering.rs` is the active GLES dispatcher. It selects pending registered presenters, prevents another frame while a KMS page flip is outstanding, and renders the immutable scene through `legacy compositor backendGlesOutputBackend`.
- `legacy compositor backendOutputRegistry` enforces one presenter per output and one presenter per device-local CRTC. VBlank is matched by both DRM device identity and CRTC; `frame_submitted` advances the legacy compositor backend swapchain only when a frame is pending.
- Session pause and normal shutdown disable every legacy compositor backend presenter before dropping its swapchain, GLES context and shared GBM device. Activation reconstructs GBM, GLES, KMS surfaces, published outputs and presenters. Device refresh disables and removes the previous presenter set before rebuilding it.
- `legacy compositor backendDrmOutput` already submits the decoded wallpaper texture element together with Wayland surfaces and native shell elements. The immutable wallpaper snapshot carries its fit mode; the renderer consumes that mode. `poll_wallpaper_decode` requests output frames when asynchronous decode first becomes ready.

The video pipeline is therefore beyond the initial adapter stage: the GLES dispatcher and per-output legacy compositor backend lifecycle are wired in source. This is not yet proof of successful physical presentation.

### Remaining video-pipeline work

1. Remove the now-unreferenced legacy `DrmPresentationBackend` / `DrmOutputFrameCoordinator` lifecycle from `DrmSurfaceManager`. Its KMS surface discovery, exclusive CRTC ownership, handoff recovery metadata and explicit `clear()` teardown remain required and must be preserved.
2. Complete mode-change transaction coverage across the logical output manager and legacy compositor backend presenter, including rollback after render failure and confirmation only after the matching CRTC VBlank.
3. Add focused tests for presenter registry identity, pending-frame/VBlank behavior, lifecycle rollback and wallpaper completion redraw where test seams permit.
4. Remove obsolete legacy presentation modules and their dependencies only after the audit proves they have no required recovery or cleanup responsibility.
5. Run one grouped GitHub Actions verification after the implementation block, then continue with ISO and physical display validation. A green CI run does not establish hardware presentation.

This status is based on current source inspection on `main`; no new build, test, CI, ISO or physical hardware run is claimed by this documentation update.


## Legacy CPU/KMS presentation audit — 2026-11-30

- Commit `be2c435` removed the standalone CPU presentation backend and GBM framebuffer pool, and removed the CPU VBlank fallback from the live DRM event handler.
- Commit `217842f` restored the required DRM node acquisition for KMS surface initialization and fixed the grouped Rust formatting/build issues.
- GitHub Actions run `46504811015` completed successfully: dependency security audit, Rust formatting, Fedora workspace build/tests, and native media/desktop compatibility all passed.
- A fresh call-site audit confirms the live VBlank path is owned by `legacy compositor backendOutputRegistry`; no legacy CPU VBlank fallback remains.
- Remaining orphaned legacy state is still attached to `ManagedDrmSurface`: `DrmPresentationBackend`, its frame coordinator/resource registry, the legacy presentation lifecycle and the old staged-mode/rollback methods. legacy compositor backend's active `legacy compositor backendDrmOutput` independently owns frame-pending state and mode staging/rollback. Remove the duplicate lifecycle only after replacing the pre-handoff manager checks with explicit surface-transfer invariants.
- The failed legacy compositor backend-constructor recovery primitive, retained connector/native-mode metadata, CRTC ownership map, and checked KMS `clear()`/device-removal cleanup are active safety responsibilities. They are not orphaned and must remain.
- The unregistered `src/OpenGL ES/` implementation tree remains a separate cleanup task. It is not compiled by the compositor's `lib.rs` and is not part of the active GLES renderer; inspect any generic helpers and historical documentation before deleting it.
- This is a source and CI audit only. No physical display or ISO boot validation is implied.



## DRM surface manager simplification — 2026-11-30

The next task from the legacy CPU/KMS audit has been implemented on `main`:

- `ManagedDrmSurface` no longer owns `DrmPresentationBackend` or duplicate staged-mode/pending-frame state.
- `DrmSurfaceManager` no longer exposes legacy mode staging, batch rollback, VBlank completion or presentation-backend accessors. The physical presentation and mode transaction owner is `legacy compositor backendDrmOutput` only.
- Surface initialization no longer creates a parallel presentation backend.
- `take_for_legacy compositor backend` now transfers the idle native `DrmSurface` together with connector, native timing and CRTC recovery metadata. No legacy presenter state needs to be drained because the manager never submits frames.
- If legacy compositor backend's constructor consumes the surface and fails, `restore_after_failed_legacy compositor backend_handoff` recreates it from the retained CRTC/connector/mode tuple. The recovery path remains intact.
- The manager still tracks CRTC ownership for surfaces not yet transferred, and retains checked `clear()` / confirmed physical-removal cleanup. These paths must not be deleted with the legacy presentation code.

The manager is now a DRM surface discovery/ownership/recovery component, not a presentation component. legacy compositor backend GLES remains the sole active presentation owner. Logical output publication still needs a coordinated acknowledgement boundary around physical modeset completion.

Commits:
- `a0291b3` — remove legacy presentation lifecycle from surface manager
- `1441ef4` — retain explicit failed-handoff surface recovery
- `6689d70` — initialize DRM surfaces without legacy presenter state

The follow-up documentation records this ownership split. GitHub Actions for the new commits have not yet been observed; no physical display or ISO validation is implied.



## Custom KMS lifecycle removal — 2026-11-30

A second source/call-site audit removed the now-unreachable custom KMS frame lifecycle:

- Unregistered and deleted `drm/presentation.rs`, `drm/presentation_backend.rs`, `drm/frame_coordinator.rs`, `drm/gpu_frame_resource.rs` and `drm/gpu_frame_resource_registry.rs`.
- Removed the obsolete `drm_presentation` test registration and its test source; deleted the unregistered frame-coordinator test source too.
- The active presentation owner is exclusively `legacy compositor backendDrmOutput` / `legacy compositor backendOutputRegistry`. The removed modules had no live runtime call sites; remaining code references were confined to their old adapter, tests and the unregistered OpenGL ES source tree.
- Kept the native DRM surface discovery and pre-handoff CRTC ownership manager, the legacy compositor backend handoff/recovery metadata, checked KMS cleanup and confirmed-device-removal release.

Next audit: inventory and remove the unregistered `components/aurea-compositor/src/OpenGL ES/` tree and all stale references, while retaining any generic source that has a real active GLES consumer. Also close the logical-output publication versus physical KMS modeset acknowledgement gap. Run and inspect grouped CI after this implementation block. No physical display or ISO validation is implied.



## OpenGL ES tree retirement and current CI — 2026-11-30

- Deleted all 69 source files under `components/aurea-compositor/src/OpenGL ES/`, all 11 unregistered OpenGL ES unit-test files and all 9 old OpenGL ES GLSL shader files in one tree commit `85818590`. The current Git tree contains zero files in those paths.
- The five orphaned custom DRM presentation/lifecycle modules and their associated tests were also removed in the preceding commits. `drm.rs` no longer registers the custom presentation state machine, backend, frame coordinator or external-ownership resource registry.
- The remaining compositor rendering owner is legacy compositor backend GLES2/EGL through `legacy compositor backendDrmOutput` and `legacy compositor backendOutputRegistry`. `DrmSurfaceManager` is limited to pre-handoff native KMS surface ownership and safe recovery/cleanup.
- Renamed stale manager errors so a missing managed surface is no longer reported as an unsupported logical mode, and an already-retained surface is reported as an ownership conflict.
- CI first identified one rustfmt-only line-wrap issue in the new error display; it was corrected in commit `00c787e`. Formatting is now green. The Fedora workspace build/tests, native media compatibility and dependency audit are still running in workflow `46509846338` at the time of this note.

Do not claim the block green until all four jobs complete successfully. The logical/physical output modeset acknowledgement gap and real hardware presentation remain open.



## Retired CPU GBM helper removal — 2026-11-30

- Removed the unreachable CPU-to-GBM upload chain: `gbm_buffer_allocator.rs`, `gbm_buffer_writer.rs`, `gbm_framebuffer.rs` and `gbm_upload_layout.rs`.
- Removed the single-purpose RGBA packing test and the `modeset_transaction.rs` compatibility re-export, which had no call sites.
- Removed the corresponding declarations from `drm.rs`. Kept `drm/gbm.rs`: the shared GBM device manager remains required by legacy compositor backend's active `GbmAllocator` / `GbmFramebufferExporter` pipeline.
- Updated the DRM module header to state the active ownership boundary: legacy compositor backend GLES `DrmCompositor` owns output presentation; no custom AureaOS CPU-upload/page-flip backend is registered.

A fresh grouped CI run is required for this cleanup. The preceding run had already passed formatting, workspace/compositor checks, workspace/compositor tests and native media compatibility; its dependency-audit steps completed successfully, but the workflow had not reached a terminal state before the next push.



## Retired OpenGL ES presentation selector removal — 2026-11-30

- Deleted `presentation_selector.rs` and removed its public module declaration from `lib.rs`. It exposed only DirectOpenGL ES and CPU-readback Compatibility paths, neither of which belongs to the approved GLES architecture.
- Reworded GPU-manager documentation to refer to GLES renderer validation and to make clear that candidate GPU selection does not prove cross-GPU import/readback or scanout compatibility.
- The preceding workflow for commit `1341e97` completed all four jobs successfully: formatting, Fedora workspace build/tests, native media compatibility and dependency audit. A new workflow for `50347be` is running to validate this final selector removal.



## Final verification — 2026-11-30

GitHub Actions run `46511207941` for commit `50347be9f6d452618f57a3f168a2068f954407fd` completed successfully. All four jobs passed: Rust formatting, locked dependency security audit, Fedora 45 workspace build/tests (including compositor DRM+GLES check and tests), and Fedora 45 native media/desktop compatibility.

The verified source cleanup removes the unregistered OpenGL ES tree/shaders/tests, OpenGL ES presentation selector, custom KMS presentation backend/frame coordinator/resource registry, and unused CPU-to-GBM upload helpers. Active presentation remains legacy compositor backend GLES2/EGL through `legacy compositor backendDrmOutput` and legacy compositor backend `DrmCompositor`.

This green CI result is not physical-display validation. ISO build/boot, actual scanout on representative hardware, and the logical OutputManager versus physical KMS mode-change acknowledgement transaction remain open.


## KMS lifecycle ownership split — 2026-11-30

- `DrmSurfaceManager` is now a passive pre-handoff ownership registry. Its old `clear()` method and KMS-side-effecting `Drop` implementation were removed.
- Explicit disable/cleanup moved to `server/drm_surface_lifecycle.rs`. It attempts every untransferred surface, removes only successfully disabled entries and retains failed surfaces plus CRTC ownership for retry.
- legacy compositor backend presenters are disabled only through `legacy compositor backendOutputRegistry` and legacy compositor backend's `DrmCompositor`. Session pause, connector refresh and integration rollback disable transferred presenters first, then clear any surfaces still awaiting handoff.
- Failed `legacy compositor backendDrmOutput::new` construction still reconstructs the consumed native surface from the retained CRTC/connector/mode tuple through `DrmDevice::recreate_surface`. The helper is named `restore_unhanded_surface`; no legacy presenter is reintroduced.
- The first CI attempt exposed formatting-only differences, which were fixed in follow-up commits. Treat full validation as pending until the workflow for the current HEAD completes.


## Verification result — 2026-11-30

GitHub Actions run `46513898787` for commit `9c8f93659d1efffe6ee678190873be4e73f111ae` completed with **success** for all four jobs: formatting, Fedora 45 workspace build/tests, native media/desktop compatibility and dependency security audit. The main job passed workspace check, compositor DRM+GLES check, workspace tests and compositor DRM+GLES tests. This validates the source-level KMS lifecycle ownership split and shutdown routing; it does not certify physical monitor scanout or a booted ISO.


## Fedora 45 graphics runtime package closure — 2026-12-01

The KIWI image package manifest now explicitly installs `mesa-libEGL`, `libglvnd-egl`, `libglvnd-gles` and `mesa-dri-drivers` alongside `mesa-libgbm` and `libdrm`. Fedora 45's `mesa-libEGL` runtime depends on the DRI drivers, GBM and EGL dispatch; `libglvnd-gles` provides the GLESv2 runtime interface and depends on Mesa EGL. Keep `libX11` available as a runtime library dependency of Mesa EGL even though AureaOS ships no X11 server/session: it must not be listed in KIWI's uninstall package set. The Fedora `config.sh` hook now checks those six RPMs and the `libEGL.so.1`, `libGLESv2.so.2`, `libgbm.so.1` and `libdrm.so.2` sonames before compiling/installing the desktop. This closes a concrete mismatch in the image package contract; it does not yet prove the compositor boots or presents a frame. Re-run KIWI prepare/create and inspect the target root's dynamic libraries and systemd/logind session startup before claiming boot readiness.


## UEFI GRUB2 display sizing — 2026-12-01

The direct Fedora Media Writer USB test on 2026-11-29 booted past the initial GRUB/kernel stage but then stalled on a repeating log screen; Ctrl+Alt+F3 did not switch to another console. A separate Ventoy attempt had an unrelated `root=live:/dev/ventoy` dracut error, so Ventoy is not the sole cause: the direct-written USB also stalled.

The user additionally reports that GRUB2 itself appeared reduced/small rather than filling the display. The KIWI profile previously selected only `<bootloader name="grub2"/>`, leaving its video mode implicit. Commit `6ce4c82` now explicitly requests GRUB's graphical terminal and keyboard input, keeps the menu visible, and tries common UEFI GOP modes in descending order (1920x1080, 1600x900, 1366x768, 1280x800, 1280x720, 1024x768, auto). GRUB can only use modes exposed by the firmware; verify the generated `grub.cfg` and the actual mode list on the Lenovo before claiming full-screen behavior is fixed.

Keep the two failures separate in diagnosis: (1) GRUB presentation/mode selection; (2) post-kernel Live boot stall. The existing ISO architecture doc's boot verification must be performed on the exact checksum-verified ISO written directly by Fedora Media Writer. Capture GRUB `videoinfo` output (press `c` at menu, run `videoinfo`, then `exit`) and, for the repeating log stall, boot with `rd.debug rd.kiwi.debug` and preserve the final dracut/systemd messages. No physical boot success is implied by this configuration change.


## Physical UEFI boot investigation — 2026-12-01

User's direct Fedora Media Writer test on 2026-11-29 reached the boot process, then stalled with repeating logs; Ctrl+Alt+F3 did not switch to a usable console. User separately reports GRUB2 appeared reduced rather than filling the display. This is distinct from an earlier Ventoy attempt that showed a dracut `root=live:/dev/ventoy` lookup error; do not attribute the direct-written USB failure to Ventoy.

GRUB2 mode selection is explicitly configured in `tools/iso/fedora/config.xml` using `output_console="gfxterm"`, keyboard input, and a descending list of candidate modes ending in `auto`. KIWI's current schema documents `video_mode` as the value passed to GRUB `gfxmode`, and the GRUB manual confirms comma-separated fallback modes are valid. Only firmware-exposed modes can be selected; the exact candidate ISO still needs `videoinfo` and physical verification.

A concrete kernel console misconfiguration was found: the image used `console=tty0 console=ttyS0,115200n8` despite no serial console being configured for this laptop. Linux documents that with multiple console devices, output is sent to all and the last registered device is normally used for `/dev/console`; if that device is unavailable, the kernel can associate `/dev/console` with the first registered device instead. Therefore the unused `ttyS0` argument was an unnecessary serial-console request, but it is not proven to have diverted the recovery shell or caused the boot loop. Commit `853bc56` removes that ambiguity and leaves the image explicitly display-console-only with `console=tty0`. Treat this as configuration cleanup, not as the identified root cause.

Next validation must use a freshly built, checksum-verified ISO written directly by Fedora Media Writer. At GRUB press `c` and run `videoinfo` to record available GOP modes. First try KIWI's generated failsafe entry, which adds `nomodeset` and runlevel `3`; this helps separate a KMS transition problem from an earlier Live-root problem. For a diagnostic boot, edit the kernel line and append `rd.shell rd.debug rd.kiwi.debug=1 log_buf_len=1M` (do not leave debug flags enabled in the release image); capture `/run/initramfs/rdsosreport.txt`, `/run/initramfs/init.log`, `/run/initramfs/log/boot.kiwi`, `journalctl -b`, `dmesg`, and exact `/proc/cmdline`. Do not claim boot success from XML validation or CI alone.


Target hardware context: the Lenovo is reported as an AMD A9 dual-core system with 8 GB RAM; the exact Lenovo model and the actual UEFI GOP mode list remain unknown. User prefers direct physical-hardware validation and does not want QEMU to replace that test.


## EFI/GRUB/initramfs validation correction — 2026-12-01

A schema/code review found a mismatch between the product boot policy and the KIWI image selector: the project explicitly excludes Secure Boot for Roma 1.0, but the image used `firmware="uefi"`. KIWI's schema defines `efi` as the standard EFI layout and `uefi` as the Secure Boot layout. The profile now selects `firmware="efi"`; Secure Boot remains out of scope. The GRUB video list now starts with `auto` so GRUB tries the firmware-preferred mode before the explicit common-resolution fallbacks.

The previous structural validator only checked the El Torito catalog and extracted Live SquashFS. It did not inspect the actual appended EFI FAT boot image, generated `/boot/grub2/grub.cfg`, kernel command line, kernel/initrd files, ISO volume ID or the KIWI Live module inside initramfs. The validator now extracts El Torito boot images using xorriso's `-extract_boot_images`, reads the EFI FAT image with mtools, checks `BOOTX64.EFI` and `earlyboot.cfg`, inspects the generated GRUB menu and boot arguments, checks that the ISO volume ID is `CDROM`, and runs `lsinitrd` to confirm `kiwi-live` is present. Host and CI build dependencies now explicitly include mtools and dracut tools.

This change makes structural evidence materially stronger but does not prove that the image boots on the Lenovo. A fresh Fedora 45 KIWI prepare/create run and direct Fedora Media Writer hardware boot are still required. Do not report the ISO as boot-verified until those tests pass.


## Recovery console profile output correction — 2026-12-02

The Fedora image hook now writes real newline escapes in /etc/profile.d/aurea-recovery.sh; the previous double-escaped printf formats printed literal backslash-n sequences on tty2. This only corrects recovery-console readability. It does not change the graphical session or establish ISO/hardware validation. Include it in the next grouped verification.


## Current desktop failure/recovery behavior — 2026-12-02

The current aurea-live-session wrapper waits up to 60 seconds for a DRM card, runs aurea-desktop once, prints the exit status to tty1, and returns the compositor's status to systemd. The unit now explicitly uses `Restart=no`: a failed compositor is not automatically relaunched into a visible restart loop. The separate physical recovery login is provided by getty@tty2.service and the aurea-recovery account. Older development-log entries describing a tty1 recovery shell are historical and are superseded by the current wrapper behavior.
## Virtual workspace desktop state — 2 December 2026

- Four compositor virtual workspaces each own an independent `WallpaperManager`.
- All workspaces start with the embedded `aureaos-blue-flow` wallpaper and Fill mode. The startup wallpaper preference is copied to all workspaces for a consistent initial session.
- `AureaCompositor::switch_workspace` updates the window manager and compositor desktop appearance manager together before scheduling the next frame. The existing `WallpaperRuntime` switches decode selection by asset identity as frames are prepared.
- `WallpaperPreferencesStore::load_workspaces` now loads four independent wallpaper selections and fit modes. The legacy `path=` / `mode=` file remains compatible and seeds all four workspaces identically. New workspace records use `workspace.N.path` and `workspace.N.mode`; `save_workspaces` writes them atomically with mode 0600. Startup passes each workspace's wallpaper through `DesktopCompositorFactory` and `WaylandCompositorFactory` to the matching compositor manager. A user-facing wallpaper selector and Settings controls are still pending.
- Each workspace now owns an independent `DesktopItemsManager` and selected-item slot. Hit testing and frame snapshots use the active workspace; switching restores its selection and republishes it to the shell.
- The system Trash remains present in each workspace and its visual state is broadcast to all four models, keeping it synchronized.
- Every successful workspace switch starts a 2.5-second upper-left OSD. A large white seven-segment workspace number is rendered on a dark translucent plate through the existing legacy compositor backend GLES artwork cache, above panels and below the native cursor. The event loop schedules frames until the OSD expires.
- Workspace switching now translates the incoming scene over 200 ms with smoothstep easing: mapped toplevels and popups, active wallpaper, and desktop icon/selection artwork move horizontally together from the incoming edge. The native pointer and number OSD stay anchored; the existing low-alpha premultiplied neutral-blue sweep remains as a subtle interactive-accent cue below them. This is a single incoming-scene translation only: the outgoing workspace is not captured/rendered alongside it, so the exposed edge uses the desktop clear color rather than the previous desktop frame. Do not describe this as a full dual-scene cross-slide. Primary/secondary pointer presses are consumed during the 200 ms movement because hit testing remains in stable logical coordinates; the matching release is consumed too.
- Workspace item collections, positions and selections remain runtime-only. Wallpaper persistence is implemented at the store/startup layer, but the Settings UI that lets users change and save each workspace independently is not yet implemented.
- Grouped formatting/build/tests/CI and physical workspace-switch/OSD/transition validation remain pending. Do not claim hardware visibility or animation smoothness until observed A live compositor/server setter now updates one workspace wallpaper and requests output frames without changing the other workspaces..

## Dock and Launcher continuation checkpoint — 2026-12-03

The current release task is the Fedora 45 Live ISO boot and visible AureaOS desktop acceptance described in the release-critical checkpoint above. Launcher feature expansion is deferred until the boot gate passes.

### Source state on main

- Dock model: `Aurea-Shell/aurea-shell/src/desktop/dock/` is split into appearance, motion, layout, manager, quick launch, running apps, sections, system status, Quick Settings and window previews. This is state/policy infrastructure, not a complete visible Dock.
- Shared presentation contract: `Aurea-APIs/aurea-desktop-api/src/desktop/dock/mod.rs` contains the Dock presentation geometry/style/controller used across Shell and compositor.
- Launcher state: `Aurea-Shell/aurea-shell/src/desktop/launcher/mod.rs`; Shell publishes open/closed state through `DockPresentationController` in `Aurea-Shell/aurea-shell/src/runtime.rs`.
- Frame scene: `components/aurea-compositor/src/render.rs` carries Launcher open state.
- Artwork: `components/aurea-compositor/src/drm/legacy compositor backend_output/artwork.rs` draws the Dock plate, Aurea mark, Launcher dimmer/panel and shadow; `legacy compositor backend_output.rs` composes them in the legacy compositor backend GLES output path.
- Dock geometry: one continuous horizontal bar spans the full output width. Its configured bottom inset lifts it from the display edge, so it floats above the desktop rather than sitting on the physical screen border. The Aurea mark is at the left side of this bar.
- Launcher geometry: the panel is 50% of logical output width (capped at 1280 px) and 65% of logical output height (capped at 720 px). It starts at the left-side Aurea mark and extends only to the right. Its left edge remains fixed during the 220 ms opening/closing scale animation; it is never centered on the display and never expands from its center. The panel floats above and is visually anchored to the Dock's Aurea mark; the mark is composited above the panel.
- Current shared material: neutral Light `#F3F3F3`, neutral Dark `#202020`, 78% base opacity and a subtle theme-aware edge. Dock and Launcher corner radius is 12 logical pixels. Shadow is offset, not expanded.
- The approved Colosseum photograph remains the Launcher background. Use the canonical PNG in `Aurea-Design/external-resources/`; do not redraw, trace or replace it.

### Launcher power controls added — 2026-12-03

- Three labeled controls are rendered at the lower-right of the Launcher: Spegni, Riavvia, Standby.
- Artwork source: three distinct Microsoft Fluent SVGs: Power (Spegni), Arrow Clockwise (Riavvia) and Pause (Standby). Do not substitute Fluent Sleep, which depicts sleep sounds/music.
- Generator: `tools/assets/render-launcher-power-actions.sh`; it generates the labeled Launcher controls and separate high-resolution, unlabeled confirmation glyphs. RGBA assets are installed by `tools/iso/fedora/config.sh` under `/usr/share/aureaos/human-interfaces/symbols/generated/launcher-power-actions`.
- Confirmation surface: centered panel with the selected large Fluent glyph, action-specific heading, concise status/question and two buttons (Annulla plus Arresta/Riavvia/Sospendi). Pointer hit targets mirror the rendered button geometry. Keyboard confirmation/cancellation remains available through the existing modal policy.
- Compositor: `artwork.rs` draws the three 84-logical-pixel controls in a horizontal lower-right row and scales them with the Launcher transition. `pointer_button.rs` hit-tests the same animated geometry and sends `PowerActionRequested`.
- Shell: `app.rs` starts the in-process Power1 D-Bus adapter and retains the private `ShellConfirmationHandle`; `runtime.rs` creates the request, presents the confirmation panel, and dispatches explicit confirmation on a worker thread. `LogindBackend` calls systemd-logind over the system bus with interactive authorization. The compositor never invokes a power command.
- If the system bus/Power1 startup fails, the desktop continues and power actions remain disabled. A failed backend result is now retained in the visible confirmation panel instead of being silently dismissed; the obsolete unused fail-closed `power_actions.rs` stub has been removed.
- Pointer activation and confirmation/cancellation hit targets exist. Keyboard focus/navigation and accessible focus feedback remain outstanding.
- Source-level regression tests cover failed backend feedback and a disconnected worker. They have been added but have not yet been run in this work block.
- The end-to-end chain, Polkit authorization and actual shutdown/reboot/suspend behavior still require validation on the Fedora Live ISO and physical Lenovo. Never test destructive power actions on the developer workstation.

### Explicitly not complete

- Launcher panel currently has no search field, app grid, Quaero results, focus/navigation implementation or complete dismissal/focus restoration behavior.
- The Dock's quick-launch, running-app, window-preview, system-status and Quick Settings models do not yet constitute complete visible, interactive sections connected to real services.
- Intelligent and Auto-hide visibility/reveal behavior require end-to-end verification.
- Motion now has a source implementation: `DockPresentationController` owns a monotonic 220 ms Launcher transition, `LauncherPresentation` carries eased progress/visibility/activity into `RenderScene`, the GLES artwork applies opacity and a 0.94→1.0 scale while anchored to the mark, and the Calloop event loop schedules frames at 16 ms while active. Reversal samples the current progress and closing keeps artwork visible until near zero. This remains uncompiled/unverified in this work block; perform grouped rustfmt, Cargo checks/tests and CI before claiming correctness.

### Recent artwork commits

The latest geometry and project-memory commits are:
- `0c7f826` Launcher panel reduced to 50% width and 65% height.
- `0e706e3` Launcher animation keeps its left edge anchored to the Aurea mark instead of scaling from the center.
- `0f94fb2` documents the full-width floating Dock geometry in the shell layout.
- `8bbe97a` records the floating Dock and left-anchored Launcher visual contract in Human Interfaces.
- `3b436da` records the same non-negotiable layout and code-faithful visual rules in `AUREAOS_HUMAN_AI_PARTNERSHIP.md`.

No grouped rustfmt, Cargo build/tests or new CI run has been performed for this latest artwork series. No new ISO build, QEMU run or physical display validation is claimed. Next step: refine the Launcher panel's actual visual composition (search surface and application-content layout) before connecting Quaero results, focus/navigation and application activation. Keep all search and filesystem work outside the compositor; the compositor only renders supplied presentation snapshots. Preserve Fedora 45, Wayland, legacy compositor backend GLES2/EGL, modular file responsibilities and direct repository implementation.
