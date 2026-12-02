# AureaOS Development Log

Last updated: 2026-12-01  
Primary branch: `main`  
Target base: Fedora Linux 45, x86_64  
Image factory: KIWI NG

## Product contract

AureaOS is a Linux distribution whose user-facing desktop and system applications are first-party project software. The base distribution supplies the kernel, firmware, service manager and package ecosystem; it does not define the desktop experience.

- Rust.
- Wayland only.
- Smithay compositor.
- OpenGL ES 2 through EGL using Smithay's maintained GLES renderer.
- Smithay GLES2/EGL is the sole compositor rendering and presentation path.
- No Pixman or other software-renderer fallback is part of the product contract; hardware without a usable GLES2/EGL + DRM/KMS path is unsupported.
- No X11 server, XWayland, GNOME, KDE or Xfce desktop.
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
6. Continue physical validation of pointer/input, DRM/KMS, GLES2/EGL, networking and audio.

## Delivery rule

Never infer success from a command being added to the repository. Record the exact commit, workflow result, build logs, checksum and hardware test result. Preserve failed workspaces and candidate artifacts.

### Fedora 45 KIWI prepare corrections

The first real KIWI prepare attempt identified two concrete issues: the Wayland runtime package names were incorrect (now `libwayland-client` and `libwayland-server`), and KIWI's DNF5 backend passed legacy plugin names that Fedora 45 does not provide. A narrowly scoped process-local Python shim now removes only that obsolete argument. Repository metadata signature verification was also disabled for the Fedora metalink endpoints, while RPM package signature verification remains enabled.


### First Fedora 45 KIWI prepare progress

The latest run resolved Fedora packages, installed the target root tree and reached the native Rust desktop build inside KIWI prepare. Compilation stopped on an incorrect `_format` variable reference in the AVIF decoder branch. The source fix is committed; the next run must verify desktop compilation, complete KIWI prepare/create and pass structural ISO validation.

## 29 November 2026 — Fedora-first desktop architecture

- Confirmed the product boundary: Fedora/Linux supplies kernel drivers, firmware, hardware discovery, Mesa/OpenGL ES, input/session infrastructure and system services; AureaOS owns its Rust desktop, UI controls, desktop behavior and first-party functions.
- Added the authoritative [AureaOS Desktop Platform Architecture](../architecture/AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md) and its Italian companion.
- Reworked hardware policy around modern hardware OpenGL ES, legacy hardware OpenGL ES, software OpenGL ES and unsupported capability classes. The fifteen-year compatibility goal is an investigation/certification target, not a blanket hardware guarantee.
- Enabled RPM Fusion Free and Nonfree in the Fedora 45 target image through the KIWI root configuration hook. Repository enablement does not install every package or automatically install proprietary drivers.
- Updated the main technology, Fedora base, hardware, OpenGL ES boundary, initial architecture, dependency register and roadmap documents in English and Italian.
- No build, test, ISO generation or hardware validation was run for this documentation/configuration change. RPM Fusion activation in a produced image remains unverified until the next Fedora 45 KIWI build.


## 29 November 2026 — GLES2/EGL migration implementation started

The approved source of truth is `docs/architecture/AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md`. The previous OpenGL ES-only wording in this log was stale and has been corrected.

### Source changes committed to main

- Historical migration note (superseded): an earlier intermediate revision temporarily added Smithay `renderer_pixman` and retained OpenGL ES-specific surface ownership. The current product contract and current `components/aurea-compositor/Cargo.toml` are GLES2/EGL only; no Pixman renderer feature or fallback is part of the active design.
- `components/aurea-compositor/src/gles.rs`: added a narrow owner for Smithay's GBM-backed `EGLDisplay`, `EGLContext` and `GlesRenderer`. It does not implement a parallel GPU driver, allocator or presentation queue.
- `components/aurea-compositor/src/server/gles_lifecycle.rs`: added per-DRM-node GLES initialization and removal lifecycle.
- `server/state.rs`, `server/builder.rs`, `server.rs` and the DRM Udev device lifecycle now retain and initialize the GLES renderer across startup, hotplug, rollback and device removal.

### Current migration boundary — active GLES, legacy ownership remains

The active frame dispatcher in `server/rendering.rs` now renders pending outputs through `SmithayDrmOutput` and the per-device Smithay GLES2/EGL renderer. Smithay owns the active per-output GBM swapchain, KMS queueing and VBlank completion. `server/udev_events/device.rs` routes matching VBlank events to the Smithay registry first.

The migration is not complete: `ManagedDrmSurface` still contains the legacy OpenGL ES frame pool, CPU-upload pool and presentation backends. Those remain involved in failed-handoff recovery, legacy VBlank fallback and surface-manager teardown. OpenGL ES client DMA-BUF import/feedback and asynchronous resource polling also require independent GLES-native replacements before the OpenGL ES namespace and dependencies can be deleted.

### Next implementation steps

1. Replace the OpenGL ES/CPU dual pools in `ManagedDrmSurface` with a Smithay GBM buffered-surface/swapchain ownership model and a single KMS page-flip lifecycle.
2. Render AureaOS scene elements through Smithay `GlesRenderer` into the GBM DMA-BUF target, then queue that target through Smithay's DRM surface presentation path.
3. Replace the OpenGL ES-specific frame dispatcher with one renderer/presentation interface; keep DMA-BUF import, direct scanout and explicit sync optional and capability-gated.
4. [SUPERSEDED] The historical Pixman fallback proposal was rejected. The active product contract is hardware GLES2/EGL only, with no software-renderer fallback.
5. Remove OpenGL ES modules, Cargo feature/dependency edges, shaders, feedback paths, device-selection code, obsolete GPU inventory, tests and documentation only after no live code path depends on them.
6. Reconcile the installer preflight and ISO package set with EGL/GLES capabilities, not EGL/OpenGL ES support requirements.

No build, cargo check, rustfmt, test, ISO generation or hardware validation was run for these source changes. CI and physical output validation remain pending.


### 30 November 2026 — Smithay DRM output pipeline foundation

- Added `components/aurea-compositor/src/drm/smithay_output.rs`, using Smithay 0.7 `DrmCompositor`, `GbmAllocator` and `GbmFramebufferExporter` as the intended owner of output swapchain buffers, DRM framebuffer export, plane assignment, damage tracking and KMS submission.
- The adapter uses EGL's advertised renderable DMA-BUF formats, same-node GBM allocation/export and Smithay's `render_frame` → synchronization → `queue_frame` → VBlank `frame_submitted` lifecycle.
- Registered the new module in `drm.rs`.

This adapter is a migration foundation, **not yet the active output path**. It currently converts mapped Wayland toplevel/popup surface trees via `RenderScene::render_elements`; AureaOS-owned wallpaper, desktop icons, panels, context menu and other shell visuals are still drawn by the legacy OpenGL ES scene compositor and must be migrated into Smithay render elements before switching the live dispatcher. Existing `ManagedDrmSurface`, custom presentation managers, OpenGL ES/CPU framebuffer pools, `server/rendering.rs` and OpenGL ES DMA-BUF import feedback are still active. No old path has been deleted.

Smithay 0.7 API reference used for this implementation: `backend::drm::compositor::DrmCompositor`, its documented `GbmAllocator` / `GbmFramebufferExporter` constructor and `queue_frame` / `frame_submitted` lifecycle. See https://smithay.github.io/smithay/smithay/backend/drm/compositor/index.html.


### 30 November 2026 — GLES scene background connected

- Updated `drm/smithay_output.rs` so the Smithay DRM compositor obtains its frame clear color from `RenderScene::desktop().surface().background_color()` instead of accepting an independent caller-supplied color. This makes the desktop snapshot the single source of truth for the fallback background in the GLES frame.
- Kept the synchronization wait conditional on `RenderFrameResult::needs_sync()` and explicitly consumed the wait result, matching Smithay's documented 0.7 DRM compositor flow.
- Updated the DRM output initialization diagnostic to report GLES2/EGL rather than OpenGL ES as the required renderer direction.
- Added a migration-status correction to `DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md`: historical OpenGL ES descriptions now explicitly identify the legacy implementation and the active GLES migration boundary.

The Smithay adapter remains a foundation, not the active presenter. It still renders only mapped Wayland surface trees over the desktop fallback color; wallpaper, native desktop artwork and shell overlays are not yet migrated. The live dispatcher and `ManagedDrmSurface` still depend on OpenGL ES. No build, formatting, tests, CI run, ISO build or physical-display validation was performed for this change.


## 30 November 2026 — documentation alignment and GLES scene migration review

- Aligned README, English and Italian roadmaps, ISO build strategy, technical reference boundaries, desktop rendering pipeline, platform architecture, maintenance/audit ledger and assistant handoff with the approved GLES2/EGL + Smithay target and planned Pixman fallback.
- Corrected stale OpenGL ES-only wording in architecture summaries and removed renderer-specific wording from wallpaper output geometry comments. The existing push-constant byte encoder remains because the legacy OpenGL ES compositor still calls it; it must be removed or replaced when that legacy path is retired.
- Re-reviewed Smithay 0.7's public render-element APIs. Smithay provides memory-backed and texture-backed render elements, and GLES implements memory import; this is the intended integration surface for wallpaper/native artwork rather than a parallel AureaOS shader/presentation framework.
- No live wallpaper GLES element/cache or native desktop-artwork GLES renderer has been integrated in this change. The live dispatcher remains OpenGL ES. No build, formatting, tests, CI or physical validation was run.


## Native desktop startup cleanup — 2026-11-30

Removed the artificial `aurea-welcome` Wayland demo window. The desktop no longer compiles a pixel-painted fake welcome screen, spawns a child Wayland client, or supports a `--welcome-client` executable mode. The `DesktopCompositorFactory` now returns the native compositor service directly, and the Live systemd unit no longer sets the `AUREAOS_LIVE_MINIMAL` switch because there is no alternate Welcome mode to disable. Removed the Welcome-only Rust source tree and its direct `wayland-client`, `wayland-protocols`, `memmap2` and `libc` dependencies from `aurea-desktop`. Updated the Wayland lifecycle, native DRM test, pointer boot acceptance test, audit ledger and assistant handoff. Historical diagnostic captures are retained as historical records only. No Cargo build, lockfile regeneration, tests, ISO build or hardware validation was run for this cleanup.


### 30 November 2026 — Wallpaper decode moved to renderer-independent compositor ownership

- Added `desktop/wallpaper/runtime.rs`: a renderer-agnostic owner for the bounded asynchronous decoder and its completed RGBA8 CPU buffer.
- `AureaCompositor` now owns the runtime separately from `DesktopManager`; render snapshots poll it without blocking and retain ready pixels via `Arc<WallpaperPixels>`.
- Extended `WallpaperSnapshot` so a frame can carry both the compressed source asset and its decoded immutable pixels. This creates the CPU-side handoff needed by context-local GLES texture caches.
- No OpenGL ES resource is used by the new runtime.

The GLES output adapter still does not import or draw the pixels. Worker-completion redraw scheduling is also outstanding, so completion may wait for another frame request. No build, rustfmt, tests, CI, ISO or hardware validation was run.


### 30 November 2026 — Smithay GLES wallpaper texture adapter

- Added a feature-gated GLES wallpaper adapter using Smithay 0.7 `TextureBuffer` and `TextureRenderElement`.
- RGBA8 decoder output is imported as `Fourcc::Abgr8888`, which Smithay's GLES format table maps to GL RGBA/UNSIGNED_BYTE.
- Added a renderer-local content-hash cache to prevent repeated texture uploads.
- Reused the existing wallpaper fit/layout and UV clipping calculations to prepare an output-local render element.

The adapter is not yet consumed by `SmithayDrmOutput`; wallpaper is not yet visible through the GLES live path. The active server dispatcher is still OpenGL ES. No build, formatting, tests, CI, ISO or hardware validation was run.


### 30 November 2026 — Wallpaper element connected to Smithay GLES output adapter

- `SmithayDrmOutput` now owns a local `GlesWallpaperTextureCache` and prepares it from decoded pixels carried by the immutable desktop snapshot.
- The wallpaper `TextureRenderElement` is placed at the bottom of the render-element sequence, followed by mapped Wayland surface trees.
- Output dimensions are read from Smithay's active DRM mode; initial placement uses Fill and the existing wallpaper crop/UV calculation.
- Clearing the selected wallpaper drops the renderer-local cache entry; the desktop background color remains the clear fallback.

This change updates the Smithay GLES adapter only. The active server dispatcher remains on OpenGL ES, so this is not yet a wallpaper visible on physical output. Cursor and context-menu native visuals still need GLES elements. No Cargo check, rustfmt, tests, CI, ISO or hardware validation was run.


### 30 November 2026 — Smithay GLES render-element stacking correction

- Corrected `SmithayDrmOutput` element ordering: Smithay's `DrmCompositor::render_frame` contract consumes elements front-to-back, so mapped Wayland surfaces must precede the wallpaper element.
- The wallpaper is now appended after the application surface trees and remains the bottom-most background layer; it can no longer be composited over application windows due to reversed ordering.
- Confirmed the ordering contract against Smithay 0.7's DRM compositor documentation and source: https://docs.rs/smithay/latest/src/smithay/backend/drm/compositor/mod.rs.html.

This is a source-level correction in the inactive GLES adapter. The active dispatcher remains OpenGL ES; native DRM surface ownership, GLES VBlank integration and live output presentation are still outstanding. No build, formatting, tests, CI, ISO or hardware validation was run.


## 30 November 2026 — GLES migration status correction

A source review of the current `main` branch corrects several stale statements in the earlier migration history above:

- `components/aurea-compositor/Cargo.toml` no longer declares a OpenGL ES feature or direct OpenGL ES dependency. The DRM feature enables the Smithay GLES/EGL renderer and Pixman renderer features.
- `server/rendering.rs` currently dispatches pending output frames through `SmithayDrmOutput` and the per-device Smithay GLES renderer. It is not the legacy OpenGL ES dispatcher described in the earlier entries.
- The GLES output adapter already carries the decoded wallpaper texture element and the native shell overlays (context menu, desktop selection outline and cursor) were connected in subsequent commits. The old descriptions of those elements as not yet migrated are historical snapshots, not the current state.
- `server/udev_events/device.rs` routes VBlank completion to Smithay presenters first. A remaining CPU/GBM legacy presentation path is still present for outputs not owned by Smithay; it must be audited before removal.
- `ManagedDrmSurface` still owns CPU/GBM presentation bookkeeping and mode transaction/recovery responsibilities. These must not be deleted until modeset rollback, KMS disable, hotplug, session lifecycle and failed presenter handoff are handled safely.
- The `src/OpenGL ES/` source tree and OpenGL ES-specific implementation/tests/documentation still exist as unreferenced or historical migration residue and require a complete call-site/dependency audit. The migration is therefore not complete, despite the active GLES dispatcher.

The current hardware policy is documented in `docs/architecture/HARDWARE-REQUIREMENTS.md`. The installer preflight now treats 8 GiB as a recommendation rather than a hard gate and no longer requires x86-64-v3. Presence of a DRM node remains only a coarse preflight result; EGL/GLES and physical KMS presentation must be validated by the compositor.

No build, rustfmt, test, CI, ISO generation or physical hardware validation was run for these documentation and installer changes.


### 30 November 2026 — DRM surface manager presentation-lifecycle removal

- Removed `DrmPresentationBackend` ownership from `ManagedDrmSurface`.
- Removed the manager's duplicate staged-mode state, batch/rollback helpers,
  VBlank completion methods and presentation-backend accessors. Physical mode
  staging, swapchain reset, pending-frame gating and rollback remain owned by
  `SmithayDrmOutput`.
- Kept the manager's required responsibilities: connector/native-mode
  metadata, exclusive CRTC bookkeeping before handoff, transfer of the
  non-cloneable `DrmSurface`, failed-constructor surface recreation, checked
  `clear()`, and confirmed-device-removal release.
- Simplified initialization so it creates and registers the native surface
  without constructing a second presentation lifecycle.

The constructor-failure path still retains CRTC/connector/mode recovery data
outside the consumed `DrmSurface` and recreates that surface if Smithay
construction fails. The manager now contains no presentation backend,
staged-mode state, pending-frame state or VBlank handler.

Source changes are committed on `main`. CI status for these commits has not
yet been observed; no local build, formatting, test, ISO or physical-display
validation is claimed.



### 30 novembre 2026 — Rimozione dei moduli custom di presentazione KMS non raggiungibili

- Rimossi i moduli DRM `presentation`, `presentation_backend`, `frame_coordinator`, `gpu_frame_resource` e `gpu_frame_resource_registry`, non più usati dal percorso runtime GLES.
- Rimossa la registrazione della vecchia suite `drm_presentation` ed eliminati i test associati, incluso il file del frame coordinator non registrato.
- Conservato il lifecycle reale di Smithay: `DrmCompositor`, swapchain GBM, submission KMS e VBlank sono gestiti da `SmithayDrmOutput` e dal registry dei presenter.
- Conservati discovery/ownership delle superfici native e il recovery del failed handoff in `DrmSurfaceManager`.

La pulizia è stata applicata a `main`. Il successivo controllo CI deve verificare che nessun riferimento implicito o test rimasto dipenda dai moduli eliminati. Il vecchio albero `src/OpenGL ES/` resta da inventariare e rimuovere in modo controllato; nessuna verifica hardware/ISO è dichiarata.



### 30 novembre 2026 — Rimozione degli helper GBM per upload CPU non più utilizzati

- Rimossi `gbm_buffer_allocator.rs`, `gbm_buffer_writer.rs`, `gbm_framebuffer.rs` e `gbm_upload_layout.rs`: costituivano il vecchio percorso di upload CPU in buffer GBM e non avevano call site nel runtime attivo.
- Rimosso anche il vecchio namespace `modeset_transaction.rs`, che era soltanto un re-export di compatibilità senza consumatori.
- Eliminato il test dedicato al packing RGBA per il vecchio writer CPU e rimosse le dichiarazioni dei moduli da `drm.rs`.
- Il GBM attivo resta quello utilizzato direttamente da Smithay `DrmCompositor` tramite `GbmAllocator` e `GbmFramebufferExporter`; non viene eliminata la gestione del device GBM condiviso necessaria alla pipeline GLES.

La CI deve essere eseguita sul nuovo tree. La run precedente aveva già completato con successo format, check workspace, check compositor DRM/GLES, test workspace, test compositor DRM/GLES e compatibilità media; l'audit di sicurezza aveva completato i propri step ma la run non aveva ancora riportato lo stato terminale prima del nuovo push.



### 30 novembre 2026 — Rimozione del selettore di presentazione OpenGL ES non più applicabile

- Eliminato `presentation_selector.rs` e rimossa la relativa esportazione pubblica da `lib.rs`: il selettore offriva soltanto i percorsi DirectOpenGL ES e CPU-readback Compatibility, entrambi ritirati.
- Aggiornati i commenti del GPU manager per descrivere la verifica del renderer GLES e chiarire che la selezione di una GPU è una scelta candidata, non una prova di compatibilità cross-GPU o di scanout.
- Nessun percorso OpenGL ES o CPU-readback resta selezionabile dal codice attivo del compositor.

La precedente run CI sul commit `1341e97` ha completato con successo tutti i quattro job, inclusi audit dipendenze, build/test Fedora, formato e compatibilità media. La nuova run sul commit `50347be` è in esecuzione per validare anche questa ultima rimozione.



### 30 novembre 2026 — Verifica finale dopo la rimozione dei residui OpenGL ES

La run GitHub Actions `46511207941`, sul commit `50347be9f6d452618f57a3f168a2068f954407fd`, è terminata con esito **success** per tutti e quattro i job:

- Rust formatting.
- Rust dependency security audit (`cargo audit`).
- Fedora 45 build and test workspace: script validation, primo client Wayland, `cargo check --workspace`, `cargo check -p aurea-compositor --features drm`, `cargo test --workspace` e `cargo test -p aurea-compositor --features drm`.
- Fedora 45 native media and desktop compatibility.

La pipeline CI è verde sul codice che rimuove l'albero OpenGL ES, il selettore OpenGL ES, il lifecycle KMS custom e gli helper GBM CPU non più utilizzati. Non è stata eseguita una build ISO né una verifica di presentazione su monitor fisico; il gap di transazione logica/fisica dei cambi modalità rimane aperto.


### 30 novembre 2026 — Separazione del cleanup KMS dal registro delle superfici

- `DrmSurfaceManager` è ora un registro di ownership e metadati per le superfici DRM non ancora trasferite a Smithay. Non esegue più `DrmSurface::clear()` e non possiede un distruttore con side effect KMS.
- Il cleanup esplicito è stato spostato in `server/drm_surface_lifecycle.rs`: tenta la disattivazione di tutte le superfici, rimuove dal registro solo quelle disattivate con successo e conserva le superfici/CRTC per le quali il disable fallisce.
- Il percorso di handoff mantiene la recovery: se `SmithayDrmOutput::new` consuma la `DrmSurface` ma fallisce, il server ricrea la superficie con la stessa coppia CRTC/connector e il timing nativo prima di restituire l'errore.
- Il cleanup dei presenter già trasferiti resta esclusivamente in `SmithayOutputRegistry`/Smithay. Pause VT, refresh e rollback disabilitano prima i presenter Smithay e poi le superfici ancora non trasferite.
- La prima esecuzione CI sul cambiamento ha segnalato soltanto due differenze di formattazione, corrette nei commit successivi. La verifica completa deve essere considerata pendente finché non termina la run sul nuovo HEAD.


### Verifica conclusiva — commit `9c8f93659d1efffe6ee678190873be4e73f111ae`

La GitHub Actions run `46513898787` è terminata con esito **success** per tutti e quattro i job: Rust formatting, Fedora 45 workspace build/test, Fedora 45 native media/desktop compatibility e Rust dependency security audit. Nel job principale sono passati anche `cargo check --workspace`, `cargo check -p aurea-compositor --features drm`, `cargo test --workspace` e `cargo test -p aurea-compositor --features drm`. La verifica conferma il refactor del lifecycle KMS separato dal registro pre-handoff e il routing dello shutdown verso il nuovo modulo. Non costituisce certificazione su monitor fisico o validazione ISO.


### 30 novembre 2026 — Separazione del backend di rendering e ownership del modeset

- Estratto l'adattatore Smithay GLES dal dispatcher in `server/rendering/smithay_gles_backend.rs`. Il dispatcher resta responsabile soltanto della selezione degli output con frame pendenti e dell'orchestrazione del rendering; il nuovo modulo adatta il presenter Smithay al contratto `RenderBackend`.
- Incapsulati catalogo dei timing nativi e target di rollback in `KmsModeTransition`, dentro `drm/smithay_output/modeset.rs`. `SmithayDrmOutput` conserva la proprietà del compositor Smithay e delega al componente di transizione la selezione, lo staging, il rollback e la conferma VBlank.
- La conferma del frame chiude il target di rollback; un frame pendente continua a impedire rollback e nuovi modeset.
- Documentata in `README.md` la regola architetturale vincolante: un file, una responsabilità; niente moduli contenitore e niente frammentazione artificiale.
- Modifiche pubblicate su `main` nei commit `720ab62`, `b9eb5a7` e `2e03fdc`.
- **Validazione deliberatamente rinviata:** come richiesto, non sono stati eseguiti format, build, test o CI durante questo blocco. La compilazione e i controlli vanno eseguiti dopo il completamento del blocco di lavoro successivo.


## 1 December 2026 — public display manager connected to the Smithay KMS transaction path

- Added `CompositorDisplayManager`, a thread-safe implementation of the shared `aurea_desktop_api::display::DisplayManager` contract.
- Connected opaque public `DisplayId` values to compositor `OutputId` values through a reconciled mapping. The manager snapshot now carries the current supported modes, active mode, enabled state, logical position, and rational scale.
- Translated Automatic/Manual mode requests through the hardware-independent mode selector and submitted the resulting native output changes to the existing Calloop-owned configuration queue.
- Kept physical mode changes transactional: detached logical candidate, Smithay KMS mode staging, candidate-sized first frame, matching CRTC VBlank completion, Wayland publication, then KMS finalization. Failure is returned to the caller; the Wayland event loop never waits synchronously for VBlank.
- Added source tests for manual mode/scale/position translation, automatic layout-only mode preservation, safe rejection of enable/disable and primary-display changes, and primary-display preservation across reconciliation.
- Enable/disable is deliberately rejected by the public bridge until the native CRTC lifecycle has an atomic, failure-safe rollback path. VRR remains unavailable unless the complete active pipeline reports verified capability; no VRR claim is made.
- Changes are on the working branch `work/video-block-display-manager-bridge` and are under PR #27; they have not been merged to `main`.
- GitHub Actions run `46656332610` passed Rust formatting, Wayland client compilation, Fedora 45 workspace compilation, compositor DRM/GLES compilation, workspace tests, compositor DRM/GLES tests, AVIF decoder tests, and native desktop compilation against Fedora libraries. The RustSec audit passed with three allowed upstream warnings (`cgmath 0.18.0` unmaintained/unsound and `paste 1.0.15` unmaintained); no fixed upgrades are available.
- The run does not validate physical DRM/KMS output, modeset behavior on real monitors, KIWI ISO creation, or boot. Those remain outstanding hardware/image acceptance gates.


## 1 December 2026 — runtime startup and first-frame source audit

Reviewed the current main implementation across the systemd/PAM session, libseat/DRM acquisition, Udev discovery, GBM/EGL initialization, KMS output registration, Smithay presenter handoff, pointer placement and Calloop frame dispatch.

Confirmed source behavior:

- `aurea-desktop.service` starts the `aurea-live-session` wrapper as the dedicated `aurea` user, with `PAMName=aurea-desktop`, `LIBSEAT_BACKEND=logind`, seat0 and tty1. The PAM file invokes `pam_systemd.so`; it does not define a separate authentication stack.
- The wrapper executes `/usr/local/bin/aurea-desktop`. If the compositor exits, it writes the exit status to tty1 and starts a recovery shell; this wrapper does not itself implement a retry loop.
- The DRM startup path creates a libseat session, opens the primary GPU, registers Udev monitoring, opens discovered DRM devices, then initializes GBM and the per-device Smithay GLES2/EGL renderer.
- Connected connectors with modes are registered as logical outputs. Their native KMS surfaces are then transferred to Smithay presenters. The startup path rejects a DRM session with no active output and rejects a Wayland pointer that cannot be centered on the primary output.
- The initial output-frame request is issued when the Calloop event loop starts. The runtime dispatcher renders only outputs with pending frame requests, and Smithay frame ownership is completed by the matching CRTC VBlank event.
- A failure during libseat creation, primary DRM acquisition, output discovery, KMS surface setup, Smithay presenter construction or pointer placement can therefore terminate compositor startup before the wallpaper and cursor are displayed. The live-session wrapper then leaves a recovery shell on tty1.

Important limitation of this audit: source inspection identifies the exact failure boundaries, but does not identify which one is failing on the target laptop. No runtime journal, boot log or physical DRM state was available in this repository review, so no single cause is claimed.

The active renderer contract above is GLES2/EGL only. Older entries in this log that describe Pixman as a planned fallback, or describe the Smithay GLES presenter as inactive, are historical snapshots superseded by the current source and product contract. The current `components/aurea-compositor/Cargo.toml` DRM feature enables Smithay EGL/GL renderer support; it does not declare a Pixman renderer feature.

No formatting, build, test, CI, ISO generation or hardware validation was run, as explicitly requested.


### Follow-up: display failure visibility and desktop recovery behavior

A second source pass traced the exact service wrapper and initial KMS surface allocator:

- `tools/iso/scripts/aurea-live-session` runs the desktop executable once. If it exits with an error, the wrapper writes the exit status to tty1 and replaces itself with an interactive Bash recovery shell. It does not restart the compositor, so a failed graphical startup can leave the machine running at a shell rather than retrying the desktop.
- `tools/iso/systemd/aurea-desktop.service` is a `Type=simple` service bound to tty1, started as user `aurea` with `PAMName=aurea-desktop` and `LIBSEAT_BACKEND=logind`. It has no systemd restart policy; because the wrapper remains alive in the recovery shell, systemd does not see the desktop process failure as a service exit.
- KMS surface allocation walks each connected connector's encoders and selects the first compatible, not-yet-reserved CRTC. The resulting native surfaces are then passed to the Smithay GLES presenter. The allocator checks connector/encoder/CRTC compatibility, but source inspection alone cannot establish that the target laptop's firmware/kernel exposes the expected connector topology.
- The default desktop model does select the embedded `aureaos-blue-flow` wallpaper. The compositor polls its asynchronous decoder and requests another frame when the pixels become ready; a missing wallpaper file is therefore not the first suspected cause of a completely blank boot.

This narrows the next decisive investigation to the target machine's journal and DRM topology, rather than changing wallpaper code or adding another rendering path. In particular, capture the `aurea-desktop.service` journal from one failed boot and identify whether the last successful stage is libseat/DRM open, GBM/EGL initialization, KMS surface creation, Smithay presenter construction, or first frame/VBlank. No code change is justified without that runtime evidence.

No build, test, CI, ISO generation or hardware validation was run.


## 1 December 2026 — first-frame startup sequence audit

A further source pass followed the complete initial startup order in `server/builder.rs`, `output_lifecycle.rs`, `smithay_output_lifecycle.rs`, `smithay_output.rs`, `rendering.rs` and `event_loop.rs`.

The current startup sequence is:

1. Create the libseat session and open the primary DRM device.
2. Register Udev discovery and open each available DRM node through the same active seat. The already-open primary node is retained rather than opened a second time.
3. Create one GBM device per opened DRM node, then initialize the Smithay EGL display and GLES renderer on that GBM device.
4. Discover connected connectors, choose a compatible unreserved CRTC, and create the native KMS surface at the preferred timing.
5. Register logical outputs, publish their Wayland globals, and transfer each KMS surface to a Smithay `DrmCompositor` presenter. Presenter construction requires the GLES backend for the same DRM node.
6. Center the pointer on the primary output, register the Wayland socket and DRM VBlank notifiers, then enter Calloop.
7. Request the initial output frames. The dispatcher renders only pending outputs; Smithay queues the frame and completes swapchain ownership on the matching CRTC VBlank.

The live GLES presenter prepares the wallpaper texture, desktop artwork, context-menu artwork and native cursor before submitting the scene. The wallpaper is appended behind application surfaces; the native cursor is inserted at the front. This confirms that the wallpaper/cursor drawing path is not merely an unconnected prototype.

The source does not establish a deterministic failure in this sequence. In particular, the CRTC selection is compatible-mask checked, but only the target machine can confirm the actual connector/encoder/CRTC topology and whether its kernel driver accepts the selected mode and GBM scanout formats. No source-only conclusion can replace the missing boot journal and physical KMS evidence.

A diagnostic weakness remains in the recovery wrapper: `aurea-live-session` executes the compositor once, then replaces itself with a shell after either a successful exit or a failure. The systemd unit consequently remains active while the shell is open and does not automatically retry a transient compositor failure. This is a recovery-policy issue, not proof of the graphics failure's cause; changing it to an automatic restart without bounded failure handling could create an invisible restart loop.

No build, format, test, CI, ISO generation or hardware validation was run.


## 1 December 2026 — reject incomplete graphics readiness before KMS setup

The DRM output lifecycle now requires both prerequisites before creating native KMS surfaces: a GBM allocator owned by the DRM node and an initialized Smithay GLES2/EGL renderer for that same node. Previously, output setup checked GBM alone and could proceed to allocate KMS surfaces even when GLES initialization had already failed; the later Smithay presenter preflight would then abort startup. The new gate avoids that misleading partial setup and emits an explicit per-device diagnostic.

When no active output can be initialized, the startup error now includes each discovered DRM node and whether GBM and GLES2/EGL initialization succeeded. This narrows the next boot-log diagnosis to the actual failed stage without adding a software fallback or hiding the failure.

No tests, compilation, CI, ISO build or hardware validation were run, as requested.

## 1 December 2026 — VBlank routing and first visible desktop layers audit

A focused follow-up traced the active DRM notifier and render-element path in the current source:

- Startup and hotplug both register each DRM device's notifier with Calloop. The shared handler routes each VBlank to SmithayOutputRegistry::on_vblank using both the DRM node identity and the device-local CRTC handle.
- The registry advances only the presenter that owns that CRTC. A VBlank without a queued frame does not release swapchain ownership; a queued frame remains pending until Smithay confirms completion.
- The wallpaper selection defaults to the embedded aureaos-blue-flow asset. The compositor's bounded decoder is polled from the event loop, and successful decode schedules output frames.
- The active Smithay GLES presenter prepares the wallpaper texture and appends it behind Wayland surfaces. Native cursor artwork is prepared as a front-most element; pointer placement and the cursor asset warm-up are started after outputs are published.
- The initial output-frame request is made when the Calloop loop starts. The source path from output registration through render submission and matching VBlank is therefore connected; no missing VBlank dispatch or wallpaper scheduling link was found in this pass.

This remains source-level evidence only. It cannot prove that the target GPU/driver accepts the selected KMS mode, GBM scanout formats, EGL context or page-flip sequence. No runtime boot journal or hardware DRM state was available, so no physical boot cause is claimed. The next meaningful discriminator remains the first-boot journal from aurea-desktop.service and kernel DRM messages.

No code tests, compilation, CI, ISO generation or hardware validation were run, as requested.

## 1 December 2026 — DRM scanout format negotiation audit

A targeted audit investigated whether the fixed ARGB8888/XRGB8888 candidate list bypasses the primary KMS plane's real format/modifier capabilities.

- Smithay 0.7 DrmCompositor::new receives the candidate FourCC list and the EGL renderer's DMA-BUF render-format set. Its initialization reads the active DrmSurface primary-plane format/modifier inventory itself; AureaOS does not need to feed the separate plane_formats helper into this constructor.
- For each candidate FourCC, Smithay intersects primary-plane modifiers with renderer-supported modifiers, asks GBM for a swapchain allocation, exports a framebuffer, and performs a DRM plane-state test before accepting the swapchain. Unsupported combinations fail initialization rather than being assumed usable.
- AureaOS uses the same DRM-node GBM device for EGL, GbmAllocator and GbmFramebufferExporter, and passes EGL's dmabuf_render_formats to Smithay. This is the intended same-device negotiation path.
- The exported discover_primary_plane_formats helper is currently not called by the active startup path. Its absence is not, by itself, a missing negotiation step because Smithay performs its own primary-plane query internally. The helper is an independent capability-inspection API and should either gain a concrete diagnostic consumer later or be retired after a separate public-API usage review.
- The DRM feature enables Smithay backend_drm/backend_gbm/backend_egl and renderer_gl with default features disabled; the project does not enable Smithay's renderer_pixman feature. Conditional Pixman cursor code in Smithay's upstream source is therefore not evidence of an AureaOS software-renderer fallback.

Conclusion: the fixed color-format list is an ordered set of candidates, not an assertion that the hardware supports them. Smithay checks the primary plane, modifier intersection, GBM allocation/export and a test-only KMS state before creating the presenter. No change to format negotiation is justified by this audit. Actual driver acceptance on the target laptop remains unverified until the boot journal or hardware test is available.

Reference: Smithay 0.7.0 DrmCompositor source, especially constructor and find_supported_format/test_format paths: https://docs.rs/smithay/latest/src/smithay/backend/drm/compositor/mod.rs.html.

No formatting, compilation, tests, CI, ISO generation or hardware validation were run.


## 2 December 2026 — libseat activation and DRM resume audit

A source-level review followed the complete pause/resume path across `server/session_events.rs`, `server/udev_events/activation.rs`, `server/udev_events/device.rs`, `drm/device.rs`, the server builder and the Fedora session integration files.

- The systemd unit starts the native session as the dedicated `aurea` user on tty1, waits for systemd-logind, selects `LIBSEAT_BACKEND=logind`, and supplies seat0/VT1 session metadata. Its `PAMName=aurea-desktop` points to the installed PAM service, whose session stack invokes Fedora's `pam_systemd.so`.
- The libseat notifier is registered with Calloop during server construction. On pause, AureaOS releases logical pointer buttons/gestures, disables all Smithay KMS presenters while the seat still grants DRM access, cancels pending display transactions, clears native KMS surfaces, then drops GLES/EGL contexts before shared GBM devices. Only after graphics cleanup does it pause the managed DRM devices and mark the session inactive.
- On activation, the managed DRM devices are reactivated first. The resume handler then recreates GBM devices, initializes fresh per-device GLES2/EGL renderers, rebuilds native KMS surfaces, reconciles logical outputs and reconstructs Smithay presenters. Devices discovered while the seat was inactive and deferred connector changes are handled in subsequent passes.
- The ordering preserves the required ownership dependencies: KMS scanout is stopped before presenter/surface release, GLES contexts are dropped before GBM teardown, and fresh renderers exist before presenters are rebuilt. No missing resume step or definite pause/activation ordering defect was found in the inspected source.
- The PAM file and service unit are present at the paths consumed by Fedora `config.sh`; the build script installs the PAM file into `/etc/pam.d/aurea-desktop` and verifies that Fedora's `pam_systemd.so` module exists.

This review does not prove that the target laptop's logind session is granted, that libseat can open its DRM node, or that its driver initializes GBM/EGL/KMS successfully. Those remain runtime questions. The source does show that a failed renderer restore is logged and that outputs are withdrawn only after KMS presenters can be safely disabled; a failed activation can still terminate the compositor session rather than silently presenting a false desktop-ready state.

Next decisive evidence remains the first-boot journal for `aurea-desktop.service` together with kernel DRM messages. No source change was justified by this pass. No compilation, tests, CI, ISO generation or hardware validation were run, as requested.


## 2 December 2026 — native desktop panel rendering gap

A focused source trace followed Overview and App Exposé from input through the shell interaction channel into the active GLES output renderer.

- `DesktopInteractionSender` publishes `DesktopPanelKind::Overview` and `DesktopPanelKind::AppExpose`; the compositor copies that state into each immutable `RenderScene` through `with_active_panel`.
- `ShellRuntime` mirrors those requests into its semantic `DesktopPanelState`, but that shell-side state does not create a Wayland surface or a compositor-owned visual layer.
- The active `SmithayDrmOutput::render_wayland_surfaces` path consumes surface trees, desktop icons, context-menu artwork, native cursor and wallpaper. It does not consume `RenderScene::active_panel()`. The panel request therefore reaches the frame snapshot but is currently dropped before visual composition.
- `WindowManager` already owns the mapped toplevel set, active workspace and stacking order. `RenderScene` retains those toplevel handles and their logical locations, which provides a source for a real Overview/App Exposé presentation rather than a static placeholder.

This is a confirmed product gap, not a graphics-driver diagnosis. The next implementation should add a compositor-owned, output-local panel layer to the existing GLES scene, preserve the normal desktop path when no panel is active, and derive preview placement from the actual mapped toplevels. It must respect per-output origin, integer/fractional scale, output transform and clipping; the cursor must remain above the panel. The panel must not be represented as a fake app or a disconnected shell-only state.

The review also reconfirmed that the active renderer is GLES2/EGL only. No tests, compilation, CI, ISO generation or hardware validation were run, as requested.


## 2 December 2026 — reset of implementation priorities: usable first desktop

The previous panel-rendering audit identified a real unimplemented path, but Overview and App Exposé are not current delivery priorities. They are deferred until AureaOS has a visibly working base desktop and at least one usable native application.

Current source facts, separated from runtime proof:

- A default wallpaper asset named `aureaos-blue-flow` is embedded into the compositor binary at compile time. `DesktopManager::default()` selects it, `render_scene()` attaches the selected wallpaper snapshot and decoded pixels, the event loop polls the asynchronous decoder, and the Smithay GLES presenter uploads and submits the texture behind mapped application surfaces. If the decoder cannot start or decode, the documented runtime behavior is to keep rendering the solid desktop background. This proves an implemented source path, not that the wallpaper has appeared on a physical boot.
- Native cursor assets are generated and installed into the Live root, and the compositor positions and submits the cursor through its GLES output path. Again, source integration is not physical boot confirmation.
- The current Fedora image profile installs the native compositor/session, graphics stack and supporting system services. It does not install a file manager, and the repository search found no native AureaOS file-manager application. There is therefore no file-manager window or file-browsing workflow to expose in App Exposé.
- The native session is started by `aurea-desktop.service` through `aurea-live-session`. If the compositor exits, the wrapper enters a recovery shell on tty1 while remaining the service process. This can leave the machine without a graphical desktop while the service still appears active; it is a concrete startup/recovery behavior to address when returning to session reliability.

Delivery order from this point:

1. Establish and make observable a stable boot-to-native-session path; distinguish boot, logind/libseat, DRM/KMS, GLES/EGL, and compositor startup failures.
2. Make the default background and native pointer visibly reliable on the first real output. Preserve a clear solid-color fallback if wallpaper decoding fails, and make the failure visible in persistent diagnostics.
3. Deliver the minimum usable desktop shell (background, pointer, basic desktop interaction and a small native panel/launcher) without introducing GNOME, KDE, XFCE or another desktop environment.
4. Build the first native AureaOS file manager and connect it to desktop item activation and the launcher.
5. Only after real windows and applications exist, implement Overview/App Exposé and other advanced shell surfaces.

Hardware validation remains resource-limited by design: use the available development machine as one real target, architecture-review broad GPU/output paths, and later invite voluntary Linux Italia community feedback on a clearly labelled experimental ISO. No claim of universal hardware support is made.

No tests, compilation, CI, ISO generation or hardware validation were run.


## 2 December 2026 — Fedora/KIWI Live initramfs package-scope correction

A review focused on the Fedora-to-Live-root handoff found a concrete image-description defect:

- `tools/iso/fedora/config.xml` declared `dracut-kiwi-live` under `<packages type="image">`. That scope installs packages into the running Live root filesystem; it does not explicitly request the KIWI ISO boot-environment package set used to construct the initramfs.
- KIWI NG documents `flags="overlay"` as selecting the `kiwi-live` dracut module and documents `dracut-kiwi-live` as the package providing that module. Its image-description model has a distinct `<packages type="iso">` scope for the ISO boot environment. The upstream Live ISO example and schema distinguish this from `type="image"`.
- The package entry has therefore been moved from `type="image"` to a dedicated `type="iso"` block. This makes the boot-environment dependency explicit instead of relying on incidental package resolution in the Live root.
- This is consistent with the earlier recorded Ventoy failure reporting that the expected Live boot script/module was missing from initramfs. It is a strong, actionable root-cause candidate for that failure, but the original full boot log is not present in the repository, so it is not claimed as a conclusively reproduced diagnosis.
- A separate direct-written USB attempt stalled later with repeating output and must not be conflated with the earlier Ventoy/root-discovery failure. Its failure stage remains unproven until a fresh boot captures the KIWI/Dracut log and kernel command line.

The diagnostic order is now explicit: first verify the generated initramfs contains the `kiwi-live` module and its expected scripts; then verify Live medium discovery, SquashFS mount and overlay handoff; then verify systemd reaches the real root; only after that inspect logind/PAM/libseat, DRM/KMS, GBM/EGL/GLES and compositor output. GRUB video-mode selection is a separate firmware/UI issue and is not evidence of a Live-root failure.

No build, tests, compilation, CI, ISO generation or hardware boot was run for this correction. The next image build/validation must inspect the actual initramfs contents, not merely the XML declaration.


## 2 December 2026 — correction after review of physical-boot evidence

The user's Library screenshots and captured Fedora 45 KIWI log were inspected directly. They change the earlier hypothesis and supersede the immediately preceding package-scope diagnosis:

- The 29 November KIWI create log explicitly runs `rpm -q dracut-kiwi-live` inside the prepared target root, then invokes `dracut --add " kiwi-live pollcdrom "`. Dracut reports `Including module: kiwi-live` and creates the initramfs. Therefore the claim that the package was absent from the image package set, or that the KIWI Live module was wholly missing from this generated initramfs, is contradicted by the available build log.
- The immediately preceding change that moved `dracut-kiwi-live` to `packages type="iso"` was not supported by this evidence and is reverted. Keep `dracut-kiwi-live` in `packages type="image"`, where KIWI's create phase can query the package and invoke its Dracut module from the target root. Do not treat the earlier package-scope change as a fix.
- The same Dracut log does contain a real warning/error: `dracut-install` cannot install `dolly` and `veritysetup`, and the bulk install command reports FAILED. However, Dracut continues through module inclusion, dependency resolution and writes the initramfs successfully. These missing executables need a targeted assessment against the KIWI Live script's actual command paths; they are not proof that `kiwi-live` was omitted.
- A physical-screen photo from the Ventoy attempt shows systemd initrd starting, followed by the exact fatal message `Don't know how to handle 'root=live:/dev/ventoy'` and `Refusing to continue`. This is a Ventoy-specific root argument/medium-discovery failure. It must not be used to explain the direct-written USB attempt.
- Separate photos from the direct-written USB attempt show the machine progressing beyond early kernel startup into systemd userspace. The visible repeated messages are Linux audit records emitted by systemd for units including `serial-getty@ttyS0` and `NetworkManager-dispatcher`. The available photo alone does not establish whether those units are looping, whether audit output is simply flooding the console, or why the graphical service did not produce a frame. It does establish that this attempt reached a later boot stage than the Ventoy failure.
- The KIWI create log also shows the initramfs was generated despite the two failed executable installs. The later ISO validation failure in that same captured session was a separate host-side extraction/permissions problem: xorriso could not write SELinux xattrs as the unprivileged user, the validator could not extract required AureaOS files, and cleanup hit permission-denied errors. This is not a boot failure and must be fixed in the validator's privilege/ownership handling independently.
- Another later terminal screenshot shows an ISO structural/payload validation success and publication of an ISO candidate. That only proves the structural validator completed for that candidate; it does not prove a successful physical boot.

Correct diagnostic order based on the actual evidence:

1. Keep Ventoy root discovery separate; the direct-write path is the primary hardware test.
2. For the direct-written USB, establish the exact kernel command line and identify why systemd emits repeated audit records for serial-getty@ttyS0/NetworkManager-dispatcher. Inspect systemd unit dependencies and tty/console configuration; do not assume these records are the compositor's loop.
3. Establish whether `aurea-desktop.service` starts, whether PAM/logind grants the session, and whether the compositor opens any DRM device. Capture persistent journal and DRM/KMS/GBM/EGL diagnostics. The black display photo is consistent with failure before first presentation, but cannot distinguish these causes by itself.
4. Separately correct the two missing Dracut helper executables if the KIWI Live scripts require them, and fix the validator's root-owned extraction cleanup. Do not conflate either with the physical display failure.

No build, tests, compilation, CI, ISO generation or hardware boot was run during this evidence review.


## 2 December 2026 — physical boot loop: serial-console root-cause candidate

The Library screenshots were cross-referenced against the original KIWI build log and the later source commit that changed the kernel command line. This identifies a much stronger explanation for the repeating console output in the direct-written USB attempt:

- The captured 29 November KIWI build log records `GRUB_CMDLINE_LINUX_DEFAULT="console=tty0 console=ttyS0,115200n8"` and `kiwi_cmdline='console=tty0 console=ttyS0,115200n8'`. This is direct evidence that the generated image requested both the physical display console and an additional serial console.
- The direct-USB screen photos show repeated systemd audit events for `serial-getty@ttyS0`, interleaved with `NetworkManager-dispatcher` events. This matches the unwanted serial-console request far more closely than a missing wallpaper asset or a compositor-only failure. The photographs establish repeated start/stop audit records but do not by themselves prove the exact unit restart cause or whether the compositor service was reached.
- Commit `853bc563c4c0177265ceefac5eeb830918ccf3e6` (1 December 2026, “Keep Live recovery console on the physical display”) already changed `tools/iso/fedora/config.xml` from `kernelcmdline="console=tty0 console=ttyS0,115200n8"` to `kernelcmdline="console=tty0"`. The same commit also reordered GRUB video modes to prefer common explicit GOP modes before `auto`. Therefore the source currently contains the intended correction; the 29 November physical-boot evidence predates it and cannot tell us whether the corrected image fixes the observed loop.
- Fedora/Linux console semantics explain why this matters: `console=ttyS0` requests a serial kernel console, and systemd can instantiate a serial getty for that kernel console. A machine without an attached serial terminal should not be given this extra console. The intended recovery and boot console is the physical `tty0` display.
- The black-screen photograph remains a separate observable outcome. Removing the serial console may stop the console/getty churn and restore a predictable physical recovery console, but it does not yet prove that DRM/KMS, logind/libseat, EGL or the AureaOS compositor reaches first presentation.

This supersedes the earlier uncertainty about the repeated `serial-getty@ttyS0` records: there is a concrete, already-committed source correction to the kernel command line. The next physical validation must use an ISO rebuilt from a commit containing `853bc56`, written directly with Fedora Media Writer (not Ventoy), and confirm `/proc/cmdline` contains `console=tty0` without `console=ttyS0`. Then check whether the repeated serial-getty events disappear and whether `aurea-desktop.service` starts. Only after that should DRM/KMS/GLES first-frame diagnostics be used to explain any remaining black screen.

The Ventoy photo still shows the distinct explicit failure `root=live:/dev/ventoy`; it is not evidence against the direct-written USB path. The KIWI log still proves `kiwi-live` was included and the initramfs was created despite missing `dolly` and `veritysetup` helper executables; those errors remain a separate item to assess against the KIWI Live scripts. The host-side ISO validator permission failure is also separate from boot.

No build, tests, compilation, CI, ISO generation or hardware boot was run for this review.

## Native desktop startup diagnostics — 2026-12-02

The physical boot investigation identified a diagnostic blind spot in the native session wrapper: when `aurea-desktop` exited, the wrapper opened an interactive recovery shell. That kept the systemd service process alive and could make a failed compositor look like a desktop that had simply stalled.

The session integration now:
- sends standard output and errors to both journald and the boot console;
- preserves tty1 contents after the service exits;
- logs the compositor's actual exit status and points to the service journal;
- returns that status to systemd instead of hiding the failure behind an interactive shell.

This is an observability correction, not a graphics fix. It does not claim that DRM/KMS, GBM, EGL/GLES, wallpaper rendering or cursor scanout work on physical hardware. No tests, builds, CI, ISO creation or hardware boot were run for this change, in accordance with the current development instruction.

## Independent Fedora recovery TTY — 2026-12-02

The live image now keeps tty1 reserved for the native AureaOS compositor and explicitly enables Fedora's standard `getty@tty2.service` as an independent text-login path. If the graphical session fails, the operator can try `Ctrl+Alt+F2` to reach the tty2 login and inspect systemd, DRM/KMS, GBM and EGL/GLES without relying on the desktop.

A working tty2 login confirms that the kernel reached systemd userspace and that the text-console/login path is operational; it does not prove every Fedora service or graphics subsystem is healthy. If KMS/VT switching itself fails, tty2 may not become visible, so this fallback is not an absolute guarantee.

No tests, builds, CI, ISO creation or physical boot were run for this configuration change.

## Usable recovery console and graphics report — 2026-12-02

The tty2 recovery path is now designed as an immediately usable local diagnostic console:

- A dedicated `aurea-recovery` account, separate from the graphical `aurea` account, automatically receives a shell on the physical tty2 console.
- The account belongs to `wheel` and has passwordless sudo in this Live image, so it can inspect the complete boot journal and kernel/device state without an unavailable password.
- `/usr/local/sbin/aurea-diagnose` collects a timestamped report under `/var/log/aureaos/diagnostics/`: kernel command line, OS/kernel identity, failed systemd units, desktop/logind/getty status and journals, DRM nodes/connectors/modes, PCI driver binding when available, seat/session state, EGL/GLES/GBM/DRM runtime libraries, and relevant kernel/system errors.
- The report is read-only and can be generated after a failed graphical startup.

Security boundary: this is an experimental Live image for local physical testing. Anyone with physical access to tty2 has administrative access through the recovery account. Do not copy this configuration unchanged into an installed or network-exposed production system. Review the report before sharing because it contains hardware and system details.

The previous getty-only setup would have displayed a login prompt but the image has no configured recovery password; the dedicated auto-login account closes that usability gap. No build, tests, CI, ISO creation or physical boot were run for these changes.

### Recovery-console payload is now part of ISO structural validation — 2026-12-02

The ISO validator now extracts and checks the recovery-console payload from the actual Live SquashFS rather than trusting only the source configuration. It requires the tty2 getty override, the dedicated recovery account and group, the sudo policy, the executable `aurea-diagnose` command, and the tty2 login instructions. The recovery shell also prints the diagnostic command and useful journal/systemd commands at login.

A targeted review of the upstream KIWI NG boot documentation clarifies the earlier Dracut warnings: `kiwi-live` is the module required for this ISO boot path; KIWI's documented `dolly` capability is for network boot transport, while `veritysetup` belongs to dm-verity support. AureaOS boots a local SquashFS Live ISO with overlay and does not configure a dm-verity root. The historical `dolly`/ `veritysetup` messages therefore do not establish the cause of the physical desktop failure. Fedora 45 does provide `veritysetup`, and the current build pipeline already ensures that binary is present in the prepared root before KIWI create. No speculative removal of the KIWI module or switch to another Live technology is justified by those warnings.

No tests, build, CI, ISO generation or hardware boot were run, as currently instructed.

### First-start diagnostics now include the compositor's own persistent log — 2026-12-02

A review of the actual desktop entry point found that Aurea Desktop already creates a persistent per-user log at `~/.local/state/aureaos/logs/aurea-desktop.log`, recording initialization, errors and panic details. The recovery collector now includes that file in its report, in addition to the systemd journal. This is important because the compositor's Rust `tracing` messages and the desktop composition root's persistent messages are separate diagnostic streams; collecting only journald could omit the most useful startup context.

The session launcher also distinguishes three states instead of checking only for the simultaneous absence of `/dev/dri/card0` and `/dev/dri`: missing DRM directory, existing directory with no card node, and a directory with card nodes. This avoids silently missing a common device-node failure when the kernel exposes a DRM card other than `card0`.

No tests, builds, CI, ISO generation or hardware boot were run.


### First successful KMS presentation is now explicitly observable — 2026-12-02

The native Smithay output registry now emits one persistent-console/journal diagnostic for each output the first time its queued frame is confirmed complete by the matching DRM CRTC VBlank. The marker includes the AureaOS output ID, DRM node and CRTC. It is emitted only after `SmithayDrmOutput::frame_submitted()` reports completion; renderer initialization, scene rendering, queue submission, or an unrelated VBlank cannot produce this message.

This closes an important observability gap in the boot investigation: the recovery report can now distinguish a compositor that initialized its graphics stack from one that actually completed its first KMS presentation. The marker proves frame presentation completion, not that the intended wallpaper asset rather than the desktop background was decoded; wallpaper readiness remains a separate state to inspect.

No tests, builds, compilation, CI, ISO creation or hardware boot were run.


### Wallpaper decode stages are visible in the boot journal — 2026-12-02

The wallpaper runtime now writes explicit console/journal messages for the important state transitions: decode-worker startup failure, selected asset ID and compressed size, cleared selection, successful RGBA8 decode dimensions/byte count, and decode pipeline errors. These messages use the same stderr path already captured by `aurea-desktop.service` in journald and on tty1, so wallpaper diagnosis no longer depends solely on a configured Rust tracing subscriber.

The first-frame KMS marker added immediately before this change is independent: together, the logs can show whether an asset was selected and decoded, and whether a frame later completed KMS presentation. A decoded wallpaper is not itself proof that it was uploaded or visibly scanned out; likewise, a completed KMS frame may legitimately contain the desktop background if no wallpaper pixels were ready.

No tests, builds, compilation, CI, ISO creation or hardware boot were run.

### GLES wallpaper texture upload is now observable — 2026-12-02

The renderer-local Smithay GLES wallpaper cache now emits persistent-console/journal messages when it imports a decoded RGBA8 image into the output's GLES context, including dimensions, byte count and the selected ABGR8888 import format. Texture-import failures are logged before being returned to the output renderer. Cache release and the no-decoded-pixels case are also distinguished without emitting a message on every frame.

This adds the next diagnostic boundary after wallpaper decoding: asset selection/decode, GLES texture import, then the independent first-KMS-frame completion marker. These three events can now be correlated in the recovery report. A successful texture import still does not prove that the wallpaper element was generated with valid output geometry or that the displayed frame visibly contains it.

No tests, compilation, CI, ISO creation or physical hardware validation were run.

### Wallpaper render-element geometry failure is now observable — 2026-12-02

The Smithay GLES wallpaper cache now records a one-shot diagnostic if a decoded and uploaded texture cannot produce a render element for an output. The message includes source dimensions, active output dimensions, output scale and fit mode. The warning is suppressed while the same failure persists, reset when valid geometry returns, and reset when the cached wallpaper is replaced or cleared.

This isolates the next boundary after successful texture upload: wallpaper layout and output-local clipping/geometry. It does not claim that a valid render element was composited or scanned out; the independent KMS VBlank completion marker remains necessary.

No tests, compilation, CI, ISO creation or physical hardware validation were run.

### First wallpaper-bearing Smithay scene is now observable — 2026-12-02

Each DRM output now emits a one-time diagnostic when a valid wallpaper render element is present in the assembled Smithay scene. The message records output dimensions, total render-element count, mapped toplevel count and whether a named native cursor is active. It is emitted only after the wallpaper cache has produced a render element, not merely after decode or texture upload.

This closes the source-level observability chain through scene assembly: decoded pixels, GLES texture upload, valid output geometry, wallpaper element included in the Smithay scene, and finally the independent KMS VBlank completion marker. Scene inclusion still does not prove pixel correctness or physical visibility; that requires the next real ISO boot and display observation.

No tests, compilation, CI, ISO creation or physical hardware validation were run.


### Wallpaper scene assembly avoids duplicate GLES element creation — 2026-12-02

The first-wallpaper-scene diagnostic previously called the wallpaper cache's `render_element` method a second time solely to check whether the element had been generated. Scene assembly now records that fact at the exact point where the render element is created and appended. This removes a redundant geometry calculation and temporary Smithay render element on every wallpaper frame, while keeping the one-shot diagnostic tied to the element actually inserted into the scene.

This is a source-level cleanup only. It does not change wallpaper ordering, texture upload, cursor composition or KMS submission. No tests, compilation, CI, ISO generation or physical hardware validation were run, as currently instructed.


### Named-cursor animation stops when the pointer changes cursor type — 2026-12-02

A source review of the cursor render lifecycle found that the renderer-local cursor cache retained its last active Xcursor key when the pointer changed from a named cursor to `Hidden` or a client-provided Wayland cursor surface. For animated Xcursor assets, the event loop could therefore continue requesting 16 ms redraws even though that named cursor was no longer part of the scene.

The cursor renderer now clears its active animation key when the current scene has no named native cursor, then returns without creating a native cursor element. Pending asset decoding remains safely bounded; a completed but no-longer-active asset is cached without keeping the animation loop alive. Client cursor surfaces continue through the normal Wayland surface-tree path.

This is a source-level lifecycle correction. No tests, compilation, CI, ISO generation or physical hardware validation were run, as currently instructed.


### First empty Smithay frame is now distinguishable from KMS submission — 2026-12-02

A review of the complete render path confirmed three distinct outcomes: AureaOS schedules and begins a frame, Smithay may report that the scene has no damaged content (`frame.is_empty`), or Smithay may queue a real frame for KMS and later receive its matching CRTC VBlank. The GLES backend intentionally maps the empty-frame result to a successful no-op for the generic compositor lifecycle, so that outcome previously had no direct persistent diagnostic.

Each output now emits a one-shot message the first time Smithay returns an empty frame. It records output dimensions, scene element count, mapped toplevel count, whether a wallpaper element and named cursor were included, and whether a KMS mode transaction was staged. The message explicitly states that no KMS submission occurred. Staged-mode empty frames continue to fail and roll back as before.

This does not force damage or manufacture a page flip: it makes the no-submission path observable without changing Smithay's damage-tracking semantics. On the next physical boot, the empty-frame message can be compared with the wallpaper-scene and first-KMS-VBlank messages to identify whether the initial display stalls before submission or after it.

No tests, compilation, CI, ISO generation or physical hardware validation were run, as currently instructed.


### Native cursor geometry now respects Smithay logical coordinates — 2026-12-02

A source review against the pinned Smithay 0.7.0 API found that `TextureRenderElement::from_texture_buffer` expects its location and optional size in logical coordinates. The native cursor path had pre-multiplied its output-local location by the output scale and had supplied raster dimensions as logical dimensions without converting them back from the output scale. This made cursor placement and size incorrect on scaled outputs, even though the scale-1 case could appear correct.

The cursor geometry now keeps the location output-local and logical, and converts raster width/height to logical dimensions by dividing by the effective output scale before applying the user's cursor scale. The hotspot conversion remains in logical units. This keeps the pointer anchored consistently across output scale factors and avoids applying the output scale twice.

This correction is grounded in Smithay 0.7.0's texture render-element API. No tests, compilation, CI, ISO generation or physical hardware validation were run, as currently instructed.


### Wallpaper placement now uses output-local logical coordinates — 2026-12-02

The same Smithay coordinate-contract review exposed a related issue in the wallpaper renderer. Wallpaper fit/crop geometry is correctly calculated in physical output pixels, and its render-element size was converted back to logical units, but its destination origin was still passed to `TextureRenderElement` as raw physical pixels. Smithay interprets that origin as logical coordinates, so wallpaper placement could be offset on outputs whose scale is not 1.0.

The destination origin is now divided by the effective output scale before creating the texture render element. Physical crop/source calculations remain unchanged, and the texture's scale-1 source rectangle continues to use pixel-equivalent logical coordinates.

No tests, compilation, CI, ISO generation or physical hardware validation were run, as currently instructed.


### Desktop icons and context-menu artwork use logical texture geometry — 2026-12-02

The repository-wide search for Smithay texture-element construction found a third affected path: desktop icon artwork, selection outlines and context-menu artwork. Their layout helpers intentionally calculate output-local geometry in physical pixels, but the GLES artwork cache passed those coordinates and dimensions directly to `TextureRenderElement`, whose geometry is expressed in logical coordinates.

The artwork cache now receives the target output scale and converts both the physical origin and dimensions to logical units before creating the Smithay element. Both desktop-item rendering and context-menu rendering pass the effective output scale. The physical layout, clipping and hit-testing calculations remain unchanged.

This completes the coordinate-contract correction across the compositor-owned wallpaper, native pointer, desktop icons, selection outline and context-menu textures. No tests, compilation, CI, ISO generation or physical hardware validation were run, as currently instructed.


### Recovery console instructions render as real terminal lines — 2026-12-02

A source review of the Fedora image configuration found that the generated /etc/profile.d/aurea-recovery.sh used double-escaped newline sequences in its printf format strings. Bash printf therefore displayed literal backslash-n text instead of separating the tty2 recovery instructions into readable lines. The profile now uses normal newline format escapes so the recovery console banner, diagnostic command, report path and help text render as intended.

This is a small image-configuration correction. It has not yet been validated in a freshly generated ISO or on physical hardware; include it in the next grouped CI/image validation rather than treating it as boot evidence.
