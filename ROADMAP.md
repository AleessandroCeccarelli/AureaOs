<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Roadmap

This roadmap records the current implementation status and intended development priorities. It is a working plan, not a delivery schedule or a promise of release dates.

AureaOS Roma 1.0 targets Fedora Linux 45, `amd64` (x86-64).

AureaOS uses Fedora as its platform foundation (kernel, drivers, firmware, Mesa, services and repositories). The Rust desktop environment, UI toolkit, controls, system functions, core applications and product identity are developed and maintained by AureaOS. No GNOME, KDE Plasma, Xfce or other desktop-environment framework is a runtime dependency.

## Current implementation checkpoint — 10 December 2026

The desktop has been observed running on physical Lenovo hardware during the December 7–8 session, with no visible flicker and working keyboard entry points for the Launcher. This supersedes older roadmap entries that describe the desktop as not yet visible. The observation does not certify every desktop interaction or every ISO revision. Open desktop work includes contextual-menu actions, correct single-tap touchpad behavior, Launcher redesign/interactions, Dock completion, and tiling/window interaction validation.

Aurea Terminal development continues directly on `main`, in focused implementation blocks. Its backend work now includes modular PTY/runtime and screen foundations, scrollback, selection/export, search primitives, completion, tab/session management, preferences, shared Clipboard integration, and semantic command/shortcut definitions. Native application UI, menu dispatch, settings UI, persistent preferences and integrated validation remain outstanding. Complete the implementation block before the agreed grouped test/correction pass. Do not treat backend catalogs as connected UI features.

The 4–5 December delivery deadline and boot-failure statements in older entries are historical. The current priorities are desktop stability and interaction completion, Aurea Terminal completion, and repeatable boot/ISO validation tied to exact commits and artifacts.

**Dock visual correction — 13 December 2026:** the native Dock presentation is being reshaped as an edge-to-edge bottom shelf spanning the complete logical output width, flush with the lower display edge, with rounded upper corners only. The shelf keeps its Light/Dark material and semantic text colors from Human Interfaces; the Aurea launcher mark is sized to sit inside the shelf rather than appearing as a separate oversized white tile. This is an initial visual correction; application icons, running-app indicators and full Dock interaction remain separate integration work. The first four quick-launch glyphs (Store, File Manager, Browser and Mail) are now rendered from the shared Fluent symbol catalog in the active Light/Dark theme and preloaded through the existing artwork cache. Their launch actions and live running-window projection are not yet connected. Source changes are committed on `main`; compilation, rendering and physical visual verification are pending.



**Dock System Area — Fluent discovery symbol and preload — 13 December 2026:** the retained Microsoft Fluent subset now includes the dedicated 24 px Regular/Filled Bluetooth Searching SVGs, exposed through the Human Interfaces semantic name `BluetoothSearching`. The compositor's existing Fluent asset resolver and RGBA8 generator are reused; the discovery glyph is added to the per-theme, per-scale static preload set alongside Bluetooth, Wi-Fi, audio, clock and accessibility symbols. The Shell Dock status model now distinguishes Wi-Fi disabled/disconnected/connected signal buckets, Ethernet disconnected/connected with negotiated 10/100/1000 Mbps and 2.5/10 Gbps speeds, and Bluetooth idle/discovery/pairing activity; disabling Bluetooth clears transient activity. This is still a source/model and asset-preload milestone: live service adapters, Dock status snapshot publication, GLES drawing and pointer panels remain outstanding. No build, tests, CI, ISO or physical visual validation was run.



**Dock System Area — shared status channel — 13 December 2026:** added a technology-independent `DockSystemStatusSnapshot` and thread-safe `DockSystemStatusController` in aurea-desktop-api. The Shell creates and shares the controller through `CompositorCreateInfo`, maps its typed `SystemStatus` model into the API on each runtime loop pass, and the compositor captures the latest immutable snapshot in `RenderScene`. The API normalizes volume and wireless signal ranges, clears Bluetooth activity/counts when the radio is disabled, deduplicates additional service IDs and advances a revision only when visible state changes. This closes the Shell→API→compositor-scene transport path; it does not claim live service adapters or visible Dock controls. NetworkManager, PipeWire/WirePlumber, BlueZ/device services, GLES System Area artwork, hit-testing and interactive panels remain outstanding. Source committed on `main`; no build, tests, CI, ISO or hardware validation run.



**Dock System Area — first fixed glyph rendering — 13 December 2026:** GLES Dock artwork now consumes the immutable System Area snapshot in `RenderScene` and draws fixed right-anchored Fluent Volume/mute, Network, Bluetooth/searching and Clock glyphs. Their coordinates are derived from the reserved right zone, independent of running-app count and center scrolling. Disconnected/unavailable network and unavailable/disabled Bluetooth states are subdued. The corresponding Regular glyph assets are preloaded for supported themes and output densities. This is not a complete System Area: clock/date text, service adapters, control panels, hit-testing and service overflow remain outstanding. Default status is unavailable until real services publish snapshots. Source committed on `main`; no build, tests, CI, ISO or hardware validation run.



**System Status service — first NetworkManager provider — 13 December 2026:** created the separate workspace crate `aurea-system-status` with a capability-scoped `network::network_manager` adapter. The Fedora adapter reads NetworkManager over the system bus on a dedicated worker, retains/reconnects its bus connection, publishes changed snapshots over a bounded one-slot channel and never changes connections or reads credentials. The Shell composition root starts the monitor, drains events without blocking its event loop and projects network states into the existing Dock status contract; the compositor remains a snapshot consumer. Wired speed is read from the NetworkManager wired-device interface and only known rates are mapped. The architecture and current limitations are documented in [AureaOS System Status Service](docs/architecture/AUREA-SYSTEM-STATUS-SERVICE.md). This is source integration only: no build, tests, CI, ISO or physical network validation was run. Audio/PipeWire, Bluetooth/BlueZ, clock updates, peripheral providers, control panels and interaction routing remain pending.



**Unified System Settings architecture — 13 December 2026:** confirmed the product rule that Wi-Fi, Bluetooth, audio and future hardware capabilities are categories inside one native System Settings surface, never standalone applications or separate mini-panels. Added a modular Settings module registry with stable IDs and Ready/In Progress/Planned readiness, plus a technology-independent `SettingsSection` navigation request mapped by Shell to the existing category model. Updated the Dock contract so its Volume, Network and Bluetooth indicators navigate to Sound, Network and Bluetooth & Devices inside the same Settings window. The macOS-inspired two-column navigation remains adapted to AureaOS Windows 11 / Fluent visual tokens. Dock hit-testing/dispatch, full Settings page rendering and service controls are still pending. See [Settings module architecture](docs/architecture/AUREA-SETTINGS-MODULE-ARCHITECTURE.md) and [Settings design specification](Aurea-Design/SYSTEM-SETTINGS-DESIGN.md). No build, tests, CI, ISO or hardware validation was run.



**Dock → System Settings navigation — 13 December 2026:** the fixed System Area now has canonical API geometry for Volume, Network, Bluetooth and Clock glyphs and their larger pointer hit targets. Rendering and hit-testing consume the same geometry. Each click dispatches a semantic `OpenSettingsSection` request, and Shell opens the existing single System Settings surface at Sound, Network, Bluetooth & Devices or General. No separate Wi-Fi/Bluetooth/audio applications or mini-panels are introduced. Added source-level geometry/destination tests; they have not been executed. The Settings module registry now exposes stable service IDs and Ready/In Progress/Planned readiness. The selected category now travels through the shared interaction state into each immutable render frame, and the GLES scaffold draws a localized page heading plus selected sidebar marker. Full sidebar labels, responsive page layout, search, module-readiness presentation and service controls remain pending. No build, tests, CI, ISO or hardware validation was run.

## Product Direction

The first release focuses on delivering a complete and coherent AureaOS desktop experience without attempting to develop every application from scratch.

The Roma 1.0 product direction includes:

- An AureaOS-designed graphical desktop and Wayland session, developed and maintained as first-party project software.
- Window management and tiling follow familiar Windows 11 interaction patterns where appropriate, so users can move between Windows and AureaOS without relearning everyday workflows. AureaOS retains its own implementation, visual identity and Wayland-native behavior.
- AureaOS Human Interfaces and a consistent visual design system.
- Aurea Wallet as a first-party system application and a core product pillar.
- Fides, the AureaOS file manager.
- Quaero, the global search experience.
- Aurea Store, the official AureaOS application store.
- Aurea Update for AureaOS system components.
- Aurea Time for system backup and restore.
- Essential system tools and graphical configuration workflows.

Common application categories such as web browsers, email clients, and office suites will initially be covered by established third-party applications.

Aurea Store will integrate with Flathub and Flatpak to discover, install, run, remove, and update compatible third-party applications in their sandbox environments.

Developing first-party replacements for these application categories may be considered in future releases. It is not a requirement for Roma 1.0.

## Current Status

**Trusted Emoji Picker input-method path — 9 December 2026:** the compositor's input-method-v2 global is closed by default and filtered by the exact internal Wayland `ClientId`. Aurea Shell receives the other endpoint of a private Unix socket pair and starts a dedicated Wayland client over that capability; it never consults `WAYLAND_DISPLAY` or the public socket. The client binds the compositor seat and input-method manager, tracks activate/deactivate/done/unavailable events, and commits selected text only while active, with a 4,000-byte and NUL guard plus an explicit connection flush. Shell owns the client lifecycle and shuts it down before compositor teardown. The compositor-side pointer hit targets currently expose the twelve visible emoji glyphs and route selection through the Shell's input-method client. The shared Desktop API now owns a curated emoji catalog with categories and searchable keywords, plus a bounded shared search-query controller. While the picker is open, the compositor captures keyboard input as a modal surface without changing or destroying the underlying application focus; Escape dismisses it and the original application focus remains available afterwards. Search input converts the effective XKB keysym through libxkbcommon's Unicode conversion, supporting international-layout characters and accented letters instead of assuming ASCII. Backspace removes the previous Unicode grapheme cluster, Ctrl+Backspace removes the previous word, and Ctrl+A clears the query; the field displays an active-focus outline and caret. Search input is bounded to 64 grapheme clusters, and its visible tail and caret preserve grapheme boundaries. Search resets on toggle. The Emoji Picker now feeds its search keysyms through a dedicated locale-specific libxkbcommon Compose state, allowing dead-key sequences to produce composed UTF-8 search text without changing the focused application's keyboard stream. If the Compose table cannot be created, ordinary Unicode keysym entry remains available as a fallback. Full IME-driven search entry remains future work. This is a source-level integration only: no build, tests, CI, ISO or hardware validation has been run for this change. Both compositor rendering and pointer hit testing consume the same catalog. Shell also records successful insertions in a bounded, local, most-recent-first history (maximum 24 entries) under the user's AureaOS configuration directory, with catalog validation and atomic file replacement. Live filtered rendering and result hit-testing consume the same shared query, and the panel artwork cache revision includes it so each keystroke refreshes the visible result set. The shared search controller now owns a bounded highlighted-result index: Left/Right move one cell, Up/Down move one six-column row, Enter commits the highlighted result through the trusted input-method path, and mouse selection synchronizes the same index. Query/category changes reset selection to the first result. RenderScene now captures the selected index and the emoji grid draws a theme-aware accent highlight around that cell; the panel cache revision includes the index so keyboard movement refreshes the artwork. Mouse and keyboard insertion reset the highlight after committing, preventing recent-order changes from leaving the highlight on a different glyph. Full focus/accessibility polish remains outstanding. The picker taxonomy now follows Unicode Emoji 18.0 / CLDR top-level group order: All (AureaOS convenience view), Smileys & Emotion, People & Body, Animals & Nature, Food & Drink, Travel & Places, Activities, Objects, Symbols and Flags. The in-code catalog remains a curated sample, not the complete Unicode repertoire; skin tones, hair components and ZWJ combinations are Unicode-defined variants/sequences, not invented top-level groups. The asset plan pins the matching Unicode/CLDR machine-readable data as the source for the complete catalog. A deterministic, network-free generator now reads official Unicode Emoji 18.0 `emoji-test.txt` plus one or more matching CLDR annotation XML locale files, preserves fully-qualified sequence and group order, emits primary short names and merges short names/search keywords across supplied locales, and records SHA-256 input digests and entry count. Its output is isolated in `emoji_catalog_generated.rs`; the current curated sample is retained there as a bootstrap seed until the official data acquisition/review session. Focused Python fixture tests cover fully-qualified filtering, multi-locale keyword merging and invalid inputs; they have not yet been executed. The shared search now matches every query token against the multilingual keyword union, and picker category labels plus the Recently used section follow the active interface language (Italian, English, German, French, Spanish or Portuguese). The catalog generator now also derives explicit skin-tone variant relationships from fully-qualified Unicode sequences, linking a modified sequence to its unmodified base only when that base exists in the same source set. It emits a separate `EMOJI_VARIANTS` table and records its count in the source manifest; the Desktop API exposes typed variant lookup without promoting modifiers into picker categories. The curated bootstrap catalog intentionally exposes no invented variant relationships until official Unicode data is imported. Focused Rust tests cover multi-token search and category labels; they have not yet been executed. Tab and Shift+Tab plus mouse-clickable previous/next arrows cycle the active category; render snapshots, artwork-cache revisions and pointer hit-testing all use the same selected category. The current view displays up to 12 matching catalog entries in a six-column grid, and pointer selection uses that same filtered ordering. This is source-level wiring, not verified end-to-end operation: keyboard result navigation, Enter activation, Unicode keysym search and a visible focused-search treatment are wired, while broader focus/accessibility UX remains outstanding; recent persistence and category filtering are implemented, and GIF/sticker browsing is not connected. No build, tests, CI, ISO or hardware validation was run for these changes.

**Emoji Picker invocation and native panel — 9 December 2026 (initial implementation; superseded):** the standard XKB `XF86EmojiPicker` keysym (`0x10081249`, Linux evdev `KEY_EMOJI_PICKER`) and `Super+.` dispatch the same Shell-owned `ToggleEmojiPicker` action. The Shell owns the transient panel lifecycle; the compositor draws a theme-aware panel and contains pointer input within its bounds. Outside clicks dismiss it without swallowing the destination click, and Escape closes it. This entry records the initial pointer-only milestone and is superseded by the later **Trusted Emoji Picker input-method path** status above: search, category navigation, keyboard result selection, recent persistence and trusted text insertion have since been wired. The curated catalog is still not the complete Unicode repertoire; GIF/sticker browsing and broader accessibility polish remain future work. Security constraints remain: never expose the private input-method global to ordinary public Wayland clients, authorize by UID/PID alone, or use synthetic key injection/implicit clipboard writes as a fallback.


**Dedicated Emoji hardware-key compatibility — 9 December 2026:** the keyboard policy now specifies the upstream Linux standard path: USB HID Consumer usage 0x0C/0x0D9 (HUTRR101, Invoke/Dismiss Emoji Picker) is mapped by the Linux HID input layer to evdev `KEY_EMOJI_PICKER` (0x249). AureaOS will consume that semantic event without Logitech-specific matching. The default software entry point is `Super+.`; both routes must dispatch one shell-owned Toggle Emoji Picker action. This is a specification/compatibility decision only: the compositor event route, shell picker surface, focused text insertion and GIF/sticker browsing are not yet connected. No functional support is claimed until the end-to-end path exists and is validated on a standard HID keyboard.


**Static sticker decoding foundation — 9 December 2026:** `aurea-media` now exposes `decode_sticker` for bounded static PNG and WebP sticker imports. It preserves the RGBA alpha channel and rejects APNG/animated WebP in the static path, preventing accidental first-frame imports; GIF remains on the dedicated animation decoder. The API and the existing bounded still-image worker now expose static sticker decoding without adding a per-sticker thread. This is media-layer groundwork only: application import flows, visible sticker surfaces and compositor-owned animation scheduling are not yet integrated. No build, test, CI or ISO validation is claimed for this source change.


**Snap Bar and Snap Assist interaction — updated 13 December 2026:** the renderer-independent Snap Bar model exposes six selectable presets in a centered, two-row bar, with shared output-local geometry and pointer hit-testing. Each card has a localized compact caption and a separate accessible description; the captions are rendered above the six miniature zone diagrams. The active window-move grab keeps the bar visible while the pointer traverses the panel, carries the hovered preset into the GLES2 preview, and commits the matching primary zone on release; dropping outside a card preserves ordinary top-edge maximize behavior. The renderer draws one rounded translucent floating surface, six miniature zone diagrams generated from the same placement presets, and a Fluent-blue hover treatment. Animation timing is preserved while changing cards, so the panel does not restart its entrance transition on every pointer sample. Snap Assist presents remaining windows and free zones after the primary placement, supports pointer selection and keyboard focus, revalidates candidate visibility and output identity before committing, and keeps offering remaining placements until the group is complete or no actionable pair remains. Pointer motion now updates the same Snap Assist candidate/zone focus used by click and keyboard interaction; moving outside actionable hit regions leaves the current selection intact. These are source-level changes only: physical hardware interaction, Fedora 45 formatting, tests, build, CI and ISO validation remain pending.

**Windows-style corner snapping — 7 December 2026:** edge-drag snapping now distinguishes all four display corners from single-edge placement. Corner proximity takes precedence and produces the corresponding quarter-screen geometry, while ordinary edge snapping remains unchanged. This brings drag-to-snap behavior closer to Windows 11's familiar half/quarter placement model. Pure geometry regression cases were added for all four corners; they have not been executed yet. Formatting, tests, build, cargo check, CI and ISO work remain deferred to the consolidated Fedora 45 validation block.

**Workspace retile stability — 7 December 2026:** automatic/manual retile now compares each target tile with the current compositor-owned toplevel geometry before sending an XDG configure. Unchanged windows no longer receive redundant configure events, and the frame scheduler is notified only when a managed geometry update actually succeeds. This avoids unnecessary client wakeups and repeated size handshakes during surface commits and lifecycle reconciliation. Source change only; formatting, tests, build, cargo check, CI and ISO work are intentionally deferred until the next Fedora validation block. Development order confirmed: continue source implementation on `main`; once the feature block is complete, run the consolidated formatting/build/test checks natively on Fedora 45; only after those checks pass, produce and structurally validate the Live ISO. No ISO build or test run is part of the current coding block.


**Application permission broker foundation:** typed permission requests, deny-by-default policy evaluation, broker orchestration, per-operation grant verification, authenticated notification and window-management adapters, authenticated-caller resolution contracts and a process-local in-memory grant repository are now present in `aurea-desktop-api`. The in-memory adapter is explicitly development-only: it loses grants at process exit and is not suitable for production. Durable transactional storage, the concrete D-Bus credential/application resolvers, consent UI and daemon integration remain outstanding. No build or test validation is claimed for this code block.


**ISO pipeline hardening:** the main-only production-build guard passed in run [47321616679](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47321616679); structural validator changes passed in [run 47321678952](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47321678952). The current validator also checks the enabled tty2 recovery getty and its target link; this follow-up is under CI in run [47344064964](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47344064964).


### Historical checkpoint — 4 December 2026 (superseded)

**Historical deadline: 5 December 2026 — expired.** The freeze and delivery instructions below describe the plan as it stood on 4 December. They are retained for chronology only and are superseded by the 10 December status above. The desktop was subsequently observed running on the Lenovo during the 7–8 December session; that observation does not certify a fresh checksum-identified ISO. Required visible scope is the implemented wallpaper, pointer, Dock, Launcher, context menu and power panel. Quaero, Fides, app search/grid and incomplete Dock services are deferred. The previous direct-written USB stalled after kernel startup; a separate Ventoy failure occurred in dracut Live-root discovery. Neither failure is considered fixed until a fresh ISO is booted and the result observed.

### Historical desktop checkpoint — 4 December 2026 (superseded)

**Historical implementation checkpoint — 4 December 2026 (superseded):** the Dock is rendered as one continuous full-output-width floating bar with a bottom inset; the Aurea mark sits at its left. The Launcher is rendered in the Smithay GLES2/EGL artwork path, starts at the Aurea mark and extends rightward, with source geometry of 50% of logical output width (maximum 1280 px) and 65% of logical output height (maximum 720 px). Its left edge remains anchored during the 220 ms transition. Light/Dark material, 12 px shared corner radius, offset shadow and the approved original Colosseum PNG artwork are in source. The Launcher now draws its search placeholder and section headings from the active locale catalog, and the current Overview, App Exposé, Snap Layouts, context menu and power confirmation surfaces use the same runtime locale. It does not yet accept search input or display application entries. The lower-right power controls have source-level pointer-to-Shell integration. Quaero, Fides and other first-party applications are intentionally deferred and are not prerequisites for the initial demonstrable desktop. Dock application sections, status services, Quick Settings and complete visibility policy remain incomplete. CI run [47314904682](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47314904682) passed the four automated source jobs; no current ISO build, QEMU boot or physical Lenovo validation is claimed.


**Historical plan, not the current delivery order:** the active delivery scope at that checkpoint was the base desktop and a demonstrable Fedora Live ISO. First-party applications and global search are planned, intentionally deferred capabilities; they are not blockers for the current desktop milestone.

1. Complete a clean Fedora 45 KIWI `system prepare` and `system create` using the exact current `main` commit.
2. Pass the structural ISO validator, including the actual UEFI boot image, GRUB chain, kernel/initramfs, Live SquashFS, session unit, user, cursor themes and every generated runtime artwork payload used by the current compositor.
3. Boot the exact checksummed ISO on the target Lenovo through a direct UEFI USB write and reach the AureaOS desktop.
4. Verify the visible wallpaper, Dock, Launcher, native pointer, keyboard/mouse input and basic power controls; record any hardware-specific limitations rather than claiming unsupported features.
5. Only after the base desktop is demonstrated, resume Launcher input/focus, Quaero search, application activation, Fides and the remaining Dock/Quick Settings services.


**Historical plan, not the current delivery order:** the active development scope at that checkpoint was the AureaOS desktop itself. First-party end-user applications, including Fides, are deferred until the core shell is usable.

1. Implement the floating Dock as a real shell surface: three zones (Aurea/launcher and workspaces, running applications, system status), visual states, pointer and keyboard interaction, and integration with window state.
2. Implement the Launcher as a real, keyboard-first shell surface. The Aurea Dock control and the Super key must open the same Launcher; focus, dismissal and focus restoration must be reliable.
3. Implement Quaero as the single global search service used by the Launcher. Start with installed applications and system settings; add file/folder results through Aurea File Intelligence when that service is ready. Do not build a competing search engine inside the Launcher.
5. Complete the remaining desktop surfaces and interactions: overview/window switching, Quick Settings, notifications, context menus and desktop item artwork.
6. Perform one grouped Fedora Linux 45 verification and physical visual session after this desktop block; distinguish CI success from actual monitor presentation.

See [Desktop Platform Architecture](docs/architecture/AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md) and [Hardware Requirements](docs/architecture/HARDWARE-REQUIREMENTS.md).

### Historical implementation inventory — 4 December 2026 (not a current completeness statement)

- Project vision, contribution guidance, technical direction, and initial architecture documentation.
- Fedora package manifests and a bootstrap script for a minimal, terminal-only Fedora root filesystem.
- AureaOS visual design resources, including design tokens, themes, icons, illustrations, and wallpapers.
- A nine-crate Rust workspace under `components/`: `aurea-desktop`, `aurea-shell`, `aurea-desktop-api`, `aurea-compositor`, `aurea-capture`, `aurea-media`, `aurea-color`, `aurea-power-manager`, and `aurea-human-interfaces`.
- An initial `aurea-desktop` composition root that wires the desktop components together; this is not a finished desktop session or graphical interface.
- Shared desktop contracts in `aurea-desktop-api`: technology-independent display modes, per-display capability/VRR profiles, logical layout and scale, automatic/manual refresh policy, transactional display-manager interface, display lifecycle events, display color policy, keyboard layout, pointer settings, input-device capability/lifecycle, vendor-extension metadata, and Aurea Appearance theme/accessibility contracts, the shared Windows 11-inspired neutral color direction, Aurea Form identity, and Aurea Lumen environmental-adaptation preferences. These are component-level API foundations; application-facing IPC and concrete service providers remain planned.
- Initial `aurea-capture` core with validated capture target metadata, screenshot/recording request types, audio-source selection modes, and a single-session lifecycle coordinator. It does not yet capture pixels or audio.
- Shell session lifecycle coordination and shutdown handling through an event bus.
- A Smithay-based Wayland server with initial XDG shell integration, native GLES2/EGL output composition, asynchronous wallpaper presentation, native cursor rendering and initial desktop artwork. Dock, launcher and complete shell UI remain in development.
- Initial Wayland seat and XKB keyboard support, with libinput event routing under the DRM feature.
- Global Super + Ctrl + Left / Right workspace navigation shortcuts.
- Initial toplevel surface tracking and window-management structures.
- Initial four-workspace model with workspace switching and per-window assignment.
- Render-scene filtering so only mapped windows on the active workspace are drawn.
- Conversion of mapped XDG surface trees into Smithay render elements, with logical window positions and output scaling.
- DRM device discovery and lifecycle management through Udev and libseat.
- DRM device event integration with the compositor event loop.
- Session pause and activation handling for DRM devices.
- GPU inventory and rendering preference models.
- DRM connector discovery and supported display mode reporting.
- Stable output identity generation.
- Output registration, removal, configuration, and logical layout management.
- Output reconciliation when discovered display configurations change.
- Publication and removal of registered outputs as Wayland output globals.
- Shared lock-free display color controller connected from the shell runtime through the desktop API into Wayland server state.
- Initial display color policy and shell-to-compositor contracts are present. The GLES output color-processing path, ambient-sensor and solar scheduling providers, automatic policy coordination, persistence, capability reporting and visible controls remain pending validation or implementation. Aurea Lumen ambient-sensor and solar scheduling providers, automatic policy coordination, persistence, capability reporting and visible controls also remain pending.

At the 4 December checkpoint these components established the initial desktop and graphics-device foundation. The subsequent 7–8 December Lenovo session demonstrated a visible desktop. The remaining limitations and current priorities are recorded at the top of this roadmap; this historical paragraph must not be read as the present desktop status.

The Fedora KIWI profile, native desktop hook and structural validator are now committed. A complete current KIWI prepare/create and a successful Live boot are still unverified; the ISO remains unaccepted until the Lenovo boot gate passes.

### In Development / Validation

- Continue hardware-independent testing of output management and DRM lifecycle behavior.
- Validate DRM device acquisition, output discovery, hotplug, and session handling on representative physical hardware.
- Define and validate system identity, service defaults, storage layout, boot configuration, and security policy.
- Validate the Fedora Linux 45 package profile and bootstrap process against the intended repositories.

## Planned Development

The planned desktop-services architecture is **local-first**: native services and permission-controlled application APIs should work without a cloud account. System-wide spellchecking/autocorrect, personal dictionaries and text substitutions are design goals, not current code. Optional future synchronization (contacts, mail, calendars, notes, settings) must not be a prerequisite for using the desktop. The Wayland-only/GLES2-EGL target also requires a measured Flatpak application compatibility program; universal Flathub compatibility is not claimed.


### 1. Desktop and Graphics Foundation

- Complete GLES2/EGL SHM surface composition and DRM/KMS physical frame presentation.
- Complete and validate DRM/KMS mode setting and physical display configuration; an initial transactional fixed-mode path and display-manager bridge now exist, while enable/disable and physical hardware certification remain outstanding.
- Complete pointer, touch, and gesture input handling, including touchpad workspace gestures.
- Develop complete window management and desktop interactions.
- Integrate compositor rendering, presentation, and output lifecycle responsibilities.
- Validate the graphics pipeline on representative hardware.


### 2. Display Intelligence

- Extend the initial compositor-owned Display Manager provider: its shared `aurea-desktop-api` contract, live output identity mapping, snapshots/events, and Calloop KMS request bridge are implemented directly on `main`.
- Complete native CRTC enable/disable transactions with atomic rollback; the current service deliberately rejects these requests rather than publishing a false logical state.
- Complete fixed-refresh policy integration using live presentation cadence and power context; the initial mode-selection and physical fixed-mode request path exists, but adaptive policy is incomplete.
- Detect and expose VRR only after the complete GPU/driver/connector/presentation path can verify its effective range; VRR is not currently enabled or claimed.
- Integrate display policy with compositor presentation information and the DRM/KMS backend, then add automated hotplug and multi-monitor regression coverage.
- Provide Automatic — AureaOS and manual display configuration through Settings → Display & Video.
- Implement safe fallbacks for unsupported or unavailable display capabilities.
- Implement Night Light as a system-wide output color-temperature adjustment, with manual intensity, sunset-to-sunrise and custom local schedules.
- Implement and validate the Night Light GLES output stage after complete scene composition, including a safe direct-scanout path when composition is not required.
- Complete schedule activation, persistence, capability reporting and consume the shared shell-to-compositor display policy through the desktop API and Wayland server state.
- Account for color-space/transfer-function handling, output formats, HDR behavior and accessibility preferences before enabling the filter by default.

Night Light controls belong in Settings → Appearance and in the right-side Quick Settings panel. Sunset-to-sunrise scheduling requires a permission-aware location/timezone service; a custom local schedule must remain available without geolocation. The software adjustment is a display color-temperature approximation, not a claim of hardware spectral blue-light filtering.

The architecture and responsibilities are documented in [Display Intelligence](docs/architecture/DISPLAY-INTELLIGENCE.md).

### 3. Screen Capture and Recording

- Integrate the capture coordinator with shell-owned user consent, source selection, and persistent recording state.
- Define a narrow compositor frame-source contract without moving capture policy or media encoding into the compositor.
- Implement the first screenshot path with bounded asynchronous GLES/EGL readback and PNG export.
- Add XDG Screenshot and ScreenCast portal support for sandboxed clients, advertising only verified capabilities.
- Add PipeWire system-audio and microphone adapters with separate permission grants.
- Add GStreamer recording, timestamp synchronization, bounded buffering, and validated encoder/container selection.
- Validate cancellation, revocation, lock-screen exclusion, output hotplug, resource limits, and failure recovery.

The initial `aurea-capture` crate contains only request and session lifecycle coordination. The capture backend, shell UI, portal integration, audio/video pipelines and file output are not yet implemented. See [Screen Capture and Recording](docs/architecture/SCREEN-CAPTURE-AND-RECORDING.md).

### 4. AureaOS Desktop Experience

- Develop the graphical desktop shell.
- Develop the shared AureaOS Human Interfaces library and reusable UI components.
- Implement the window-management experience and desktop interactions.
- Develop system settings and essential graphical configuration workflows.
- Integrate notifications, keyboard navigation, accessibility, themes, and localization foundations.
- Build the graphical installation experience.

The desktop must provide a consistent AureaOS identity rather than relying on a third-party desktop environment.

### 5. Core First-Party Applications

Develop the applications that define the AureaOS product experience:

- **Aurea Wallet:** define its functional scope, credential model, security architecture, and storage requirements before implementation.
- **Fides:** develop the graphical file manager and common file-management workflows.
- **Quaero:** develop global search for applications, files, folders, settings, and supported system actions.
- **Aurea Store:** develop the official store interface and its Flathub/Flatpak integration.
- **Aurea Update:** implement the update experience for AureaOS-specific system components.
- **Aurea Time:** develop system backup and restore, including full-system recovery.
- **System tools:** develop the planned printer management, scanner management, and resource monitoring interfaces.

These applications must follow the shared AureaOS Human Interfaces contract and respect the separation between system responsibilities.

### 6. Third-Party Application Integration

- Integrate Flathub as an application source for Aurea Store.
- Integrate Flatpak installation, execution, removal, and update workflows.
- Present application information, provenance, permissions, and sandbox limitations clearly.
- Provide selected third-party web browsers, email clients, office suites, and other useful desktop applications.
- Keep third-party application updates separate from Fedora and AureaOS system updates.

Third-party applications are not AureaOS first-party products. Their use allows the project to focus on its own desktop, system integration, and core applications.

### 7. System Foundation and Distribution

- Complete and validate the minimal Fedora Linux 45 `amd64` foundation.
- Define system identity, default services, storage layout, boot configuration, and security boundaries.
- Validate the planned Btrfs installation layout.
- Define separate update channels for Fedora base packages and AureaOS system components.
- Establish package signing, integrity validation, and safe update procedures.
- Produce and validate a bootable development image.
- Document supported hardware and installation requirements.

### 8. Final Release Preparation

- Validate the complete desktop session on representative physical hardware.
- Validate Aurea Store and third-party Flatpak application workflows.
- Review security, permissions, accessibility, and localization.
- Complete documentation and release criteria.
- Produce and validate the AureaOS Roma 1.0 installation image.

## Early-stage project status and evolving decisions\n\nAureaOS is an embryonic project. The roadmap records current direction and sequencing, not an immutable specification or a promise that every listed idea will ship unchanged. Product names, visual identity, palette values, geometry, APIs, features, architecture and technology choices may evolve as implementation, testing, hardware validation, accessibility review and community feedback provide evidence.\n\nDistinguish design proposals, experimental code, implemented API contracts, validated runtime features and release-ready capabilities. Documentation alone is not implementation evidence. Avoid declaring experimental API or design details stable until a compatibility and versioning policy is deliberately adopted.\n\n## System time and time-zone foundation

- [x] Define the first technology-independent Desktop API contracts for Unix wall time, IANA-style zone identifiers, instant-specific UTC offsets, synchronization health and clock display preferences.
- [x] Select systemd-timesyncd as the initial Fedora synchronization backend and add it to the base package manifest; do not run competing NTP daemons.
- [ ] Implement the system provider adapter and privileged, authorized time/time-zone configuration path.
- [ ] Add shell clock/date presentation and Settings controls for time zone, synchronization and 12/24-hour format.
- [ ] Validate offline boot, RTC policy, suspend/resume and clock correction behavior.

See [System Time and Time Zones](docs/architecture/SYSTEM-TIME-AND-TIMEZONES.md). The API contracts are experimental and do not mean that a working time service already exists.

## Development Priorities

The following order describes the current engineering priorities. Some workstreams may progress in parallel when their dependencies allow it.

2. Complete the Smithay GLES2/EGL renderer integration and establish reliable physical DRM/KMS frame presentation.
3. Complete physical DRM/KMS mode setting and display configuration.
4. Implement input handling and advance the compositor's window and surface lifecycle.
5. Validate output discovery, hotplug, session changes, and display handling on physical hardware.
6. Develop Aurea Display Intelligence on top of a reliable display pipeline, including the Night Light output stage and its safe capability fallback.
7. Complete and validate the minimal Fedora Linux 45 `amd64` foundation.
8. Define image, boot, installation, security, storage, and update boundaries.
10. Develop the shared GUI foundation and AureaOS desktop experience, including Settings and Quick Settings integration.
11. Implement Aurea Capture incrementally, beginning with screenshot capture and then video/audio recording.
12. Develop and integrate the Roma 1.0 first-party applications.
13. Integrate Flathub and Flatpak through Aurea Store.
14. Validate the complete product and define the Roma 1.0 release criteria.

## Application and Component Status

The [Application and Component Catalog](docs/product/APPLICATION-CATALOG.md) is the authoritative inventory of first-party applications, desktop components, system tools, shared design resources, system subsystems, and selected third-party application categories.

The catalog distinguishes implemented prototypes from planned components and exploratory concepts. Inclusion in the catalog does not imply that a component is complete or available to users.

The Roma 1.0 product direction includes Aurea Desktop, AureaOS Human Interfaces, Aurea Wallet, Fides, Quaero, Aurea Store, Aurea Update, Aurea Time, and the system tools identified as planned for the first release.

Their scope and implementation remain subject to development and validation. Inclusion in the Roma 1.0 direction is not a claim that the components are already implemented or complete.

Aurea Display Intelligence remains a planned system subsystem. Its architecture and responsibilities are documented in [Display Intelligence](docs/architecture/DISPLAY-INTELLIGENCE.md). Initial DRM device and output lifecycle foundations exist in the compositor. Night Light's GLES processing path remains to be implemented and validated; display mode setting, VRR control, adaptive refresh policy, schedule service/persistence, capability reporting and the user-facing settings interface remain incomplete.

Sonus, Visio, and Explora remain candidates. Explora, if pursued, would be a possible future AureaOS first-party browser, not a Roma 1.0 requirement. See [Planned First-Party Applications](docs/product/PLANNED-APPLICATIONS.md) for their concept notes.

System-level passkeys, Aurea AI/ChatGPT integration, and Aurea Media API remain exploratory or candidate concepts. They are not Roma 1.0 commitments.

Third-party browsers, email clients, office suites, and other selected applications are intended to cover common application needs in Roma 1.0. They are separate from the AureaOS first-party application catalog.

## Update Domains

AureaOS distinguishes three independent update domains:

1. **Fedora base:** packages and security updates provided by the Fedora foundation.
2. **AureaOS system:** first-party desktop components, applications, services, and system-specific resources maintained by AureaOS.
3. **Flatpak applications:** third-party applications installed and managed through Aurea Store using Flatpak and supported sources such as Flathub.

Each domain requires clear ownership, integrity verification, and an update process appropriate to its responsibilities.

The mechanisms for the AureaOS system update channel and the complete store integration are not yet implemented.

## Guiding Priorities

1. Reliability before feature count.
2. A coherent and proprietary AureaOS desktop experience.
3. Graphical workflows for everyday tasks.
4. Aurea Wallet and the core system applications as first-release priorities.
5. Clear boundaries between Fedora, AureaOS components, and third-party applications.
6. Secure application installation and transparent sandbox permissions.
7. Hardware-aware behavior with safe fallbacks and respect for user preferences.
8. Modular architecture and clear ownership between system components.
9. Consistent and accessible design across first-party applications.
10. Honest reporting of implementation status, limitations, and licensing.


## Historical operational update — 2026-11-22 (superseded 4 December 2026)

At that time the immediate priority was desktop development and ISO generation was paused pending a Fedora investigation. This instruction is historical. The 5 December 2026 ISO deadline that later superseded it has also expired; consult the current status and priorities at the top of this roadmap.

The first Fedora Linux 45 Live image was generated and structurally inspected, but it is not an accepted Roma 1.0 artifact: the first real Ventoy boot on the Lenovo laptop stopped in initramfs. The current boot contract is UEFI-only; any earlier BIOS/UEFI hybrid description is obsolete. The failure was:
`can't open '/scripts/live': No such file or directory`, followed by an init kernel panic. The image is therefore not currently considered a bootable Live system.

Friday's work must begin by inspecting the existing ISO's initramfs read-only. Only after identifying the cause should the pipeline be changed. The fix must also preserve the workspace and caches after successful builds and validate initramfs contents, not merely the existence of an ISO file.

### Window organization — Overview, App Exposé and tab groups

The next window-management feature block follows the interaction principles of COSMIC while retaining AureaOS identity and its native Smithay/GLES2 compositor:

1. Build the visual Overview opened with `Super+Tab`, showing all four workspaces as cards with their window thumbnails and tile/group structure.
2. Build App Exposé opened with `Super+Ctrl+Down`, showing all mapped windows in the active workspace as selectable cards. Include inactive tabs from tab groups.
3. Promote tabbed stacking from a layout preference into a first-class group node owned by the compositor. Each group has one active member, a tab strip, stable membership and workspace scope.
4. Add pointer and keyboard interactions to create groups, switch tabs, detach members, activate windows from Overview/App Exposé and move windows between workspace cards.
5. Keep Alt+Tab as the compact conventional window switcher. Overview, App Exposé and Launcher remain separate surfaces with distinct purposes.
6. Implement Shell previews and controls as presentations of compositor-owned state; do not duplicate tiling geometry or group membership in Shell.

The design contract is documented in `Aurea-Design/DESKTOP-EXPERIENCE-SPEC.md`. These features are planned and are not represented as complete runtime functionality.

**Implementation checkpoint — tab-group foundation, 7 December 2026:** the compositor now owns a workspace-scoped tab-group model with stable IDs, ordered members, active-member selection, attach/detach operations and cleanup for unmapped/destroyed windows. Compositor entry points are present for group creation, membership changes and tab activation/focus. This is a data/API foundation only: unified tile geometry, inactive-tab scene suppression, GLES tab-strip rendering, pointer hit testing, Overview/App Exposé cards and drag/drop are still pending. No build or tests were run.


**Implementation checkpoint — one tile per tab group, 7 December 2026:** the tiling input now contains only each group's active member, and the renderer-facing scene likewise composes only that active member. Applying a tile's XDG geometry synchronizes every group member to the same tile bounds. Creating or extending a group triggers a retile. The full mapped-window iterator remains available for focus and future Exposé/Overview views. The visible tab strip, GLES drawing, pointer hit testing and complete Overview/App Exposé interactions remain outstanding. No tests or builds were run.


**Implementation checkpoint — GLES tab strip and pointer activation, 7 December 2026:** render snapshots now carry tab-group geometry and active-member position. A dedicated renderer-local GLES2 cache draws the strip background and active underline above application surfaces. Primary pointer clicks on a tab segment activate that member and transfer focus. Labels/icons, reserved client content area, keyboard navigation, drag-to-detach/reorder, animation, and complete Overview/App Exposé remain outstanding. No tests or builds were run.


## Window chrome — Fluent caption controls — 7 December 2026

The shared window chrome follows familiar Windows caption conventions: Minimize, Maximize/Restore, Close, aligned at the top-right. Human Interfaces now maps `window-minimize` to Fluent Subtract, `window-maximize` to Fluent Maximize, `window-restore` to Fluent Window and `window-close` to Fluent Dismiss; the missing Subtract SVG variants were added with Microsoft provenance retained.

The compositor now has per-window minimized state, saved pre-maximize geometry, minimize/restore/maximize/restore/close APIs, output-work-area maximize sizing, and XDG handlers for client maximize, unmaximize and minimize requests. Minimized windows are excluded from the visible scene and normal tiling; maximized windows are excluded from normal tiling until restored. Close uses the standard XDG close event.

The actual caption bar rendering, clickable button hit regions, hover/pressed feedback, title/icon presentation, Dock running-app restore entry and end-to-end user interaction are still pending. This is a functional state/API foundation, not a finished visible window frame. No tests, build, cargo check, CI or ISO build were run.


## Window chrome follow-up — Dock restore bridge — 7 December 2026

The compositor now exposes minimized-window snapshots with their workspace identities. The Dock-facing restore operation can locate a minimized surface, switch to its owning workspace, restore it, raise it, refocus it and request a new frame. Minimized surfaces remain alive and are omitted from normal scene composition and tiling. The minimize action remains compositor-owned (it is not an XDG toplevel request); client-requested maximize/unmaximize continue through XDG shell handling.

The visible shared caption bar and its pointer hit map are still not complete. Fluent symbols are registered semantically, but the GLES title-bar asset loader and rendered controls must be implemented before the buttons appear on screen. No tests, build, cargo check, CI or ISO build were run.


## Window chrome — interactive caption implementation — 7 December 2026

The compositor now captures window caption geometry in the immutable render scene and uses a dedicated `gles/window_chrome.rs` renderer to compose a 36-logical-pixel caption strip and the three top-right control regions above client surfaces. Pointer hit testing resolves the topmost eligible window and dispatches Minimize, Maximize/Restore or the standard XDG Close request. Minimized windows continue to be tracked by workspace and the compositor exposes the Dock restore bridge.

The current icon raster is a provisional geometric stand-in, not yet the retained Microsoft Fluent SVG asset. The Fluent semantic catalog and upstream SVG sources are present, but the canonical SVG-to-RGBA exporter and generated runtime assets still need to be connected. Window title text, hover/pressed/focus states, and a title-bar content inset/decoration negotiation are also outstanding. No tests, rustfmt, build, cargo check, CI, ISO build or runtime validation were run.


## Window chrome — title capture and Fluent asset exporter — 7 December 2026

The immutable render scene now captures the XDG toplevel title from Smithay's `XdgToplevelSurfaceData`. The GLES caption module rasterizes the title using the existing AureaOS Noto Sans text helper and caches title textures per renderer. A separate Fedora host script, `tools/assets/render-window-chrome-symbols.sh`, exports the official Fluent Subtract, Maximize, Window (restore) and Dismiss SVGs into light/dark premultiplied RGBA8 assets.

The exporter and its documentation are committed, but the generated RGBA assets have not been produced or wired into the runtime cache. The three caption glyphs still use the provisional fallback. The caption cache currently uses a bounded title length but still needs a strict cache-capacity policy, hover/pressed states, titlebar move/drag interaction, and decoration negotiation/inset handling. No tests, rustfmt, build, cargo check, CI, ISO build or runtime validation were run.


## Shared application platform API — 7 December 2026

The existing `aurea-desktop-api` crate is the single source of shared desktop contracts; no parallel API crate is being introduced. Its new `application` module provides the initial versioned application contract: validated application identifiers, major/minor API versions, declared capabilities, permission vocabulary and manifest validation. The application API architecture and initial developer guide now define the common system-service ownership model and the rule that first-party and external applications integrate through documented AureaOS APIs.

This is a contract foundation, not a released external SDK. An authenticated IPC transport, runtime identity binding, permission broker, persistent grant/revocation flow, installer-consumed manifest format and concrete service providers remain unimplemented. No tests, formatting, build, cargo check, CI or ISO build were run for this change.


## System service contracts — 7 December 2026

**Shared application appearance publisher — 8 December 2026:** `aurea-desktop-api::appearance` now includes an initialized in-process `AppearanceController`. It delivers the current snapshot immediately to new subscribers, broadcasts only effective changes, and prunes disconnected receivers. This is the shared in-process contract, not yet the cross-process D-Bus service or the Human Interfaces native token-to-color renderer adapter.

The shared API now includes typed contracts for the notification center (including Do Not Disturb policy), application window-management requests, and mediated WebAuthn/passkey assertions. Appearance and accessibility continue to use the existing shared `AppearanceProvider` contract. The credential API exposes only WebAuthn assertion response data and never private key material. The service implementations, user-facing consent surfaces and runtime authorization remain separate work.

**IPC decision:** AureaOS selects the D-Bus session bus for desktop application-to-service communication, consistent with the Fedora/Linux desktop service environment. The service must derive caller identity from trusted bus/OS credentials and system application metadata; it must never trust an application ID supplied in a method argument. The D-Bus interface definitions and runtime service are the next implementation block. No tests, formatting, build, cargo check, CI or ISO build were run.


## Permission broker contract foundation — 7 December 2026

The shared application API now defines the first permission-broker boundary: bounded capability requests with user-facing purpose text, explicit Granted/Denied/RequiresUserConsent outcomes, typed grant identifiers, grant records with creation/expiry/revocation metadata, and broker operations for requesting, listing and revoking grants. The authenticated caller context has no public constructor or deserialization path; it is intended to be created only by a trusted transport identity resolver.

This is deliberately not represented as a functioning security service. D-Bus peer authentication, mapping from the authenticated process to installed application identity, consent UI, policy evaluation, persistent storage, audit logging and authorization checks at each protected operation remain to be implemented. The next code block is the trusted D-Bus identity resolver and the policy/storage boundary. No tests, formatting, build, cargo check, CI or ISO build were run.


## Permission policy evaluator — 7 December 2026

The application API now includes a storage-independent `CapabilityPolicy` evaluator. It denies capabilities absent from the trusted installed manifest, defaults unconfigured capabilities to explicit user consent, supports administrator-defined deny/consent/automatic-eligibility rules, and always requires explicit consent for persistent grants. The evaluator returns policy outcomes only: it does not create grants, display consent, persist decisions or authorize system operations.

`AuthenticatedApplication` now carries declared capabilities supplied by the future trusted identity resolver. This prevents a caller from obtaining an automatic-grant decision for a capability that is not declared in its installed manifest. The resolver remains unimplemented; no application can construct this authenticated context through the public API.

Next: define a storage interface and durable grant repository, then implement the D-Bus peer identity resolver and broker orchestration. No tests, formatting, build, cargo check, CI or ISO build were run.


## Permission grant repository contract — 7 December 2026

A storage-independent `GrantRepository` contract is now part of the application API. It scopes list/find/revoke/active-grant operations to an application identity, preserves revocation records for audit, and exposes session cleanup. Permission grant records now distinguish persistent grants from session grants through an explicit session binding; a structural validator rejects inconsistent scope metadata.

No database or file format has been selected, and no repository adapter, encryption-at-rest strategy, session lifecycle hook or broker orchestration is implemented. The repository contract is an internal boundary for the trusted broker, not an API for applications to write grants. No tests, formatting, build, cargo check, CI or ISO build were run.


## Permission broker orchestration — 7 December 2026

The shared application API now contains `PermissionBrokerService`, which coordinates the policy evaluator, application-scoped grant repository, clock, grant-ID source and AureaOS consent adapter. It denies policy-rejected requests, reuses an existing active grant without prompting again, obtains explicit consent when policy requires it, persists newly issued grants, lists only the authenticated application's grants and revokes grants within that same application scope.

The service is dependency-injected and storage/transport independent. It is not yet instantiated by a system daemon. Concrete secure ID generation, trusted time source, consent UI, durable storage, D-Bus peer-to-application identity resolution, service activation and operation-time authorization hooks remain outstanding. No tests, formatting, build, cargo check, CI or ISO build were run.


## Trusted application identity resolver contract — 7 December 2026

The application API now defines `AuthenticatedCallerResolver` and two injected trust boundaries: a D-Bus credential provider that obtains UID/PID for the unique sender from the bus daemon, and an installed-application resolver that maps the verified process to trusted package/scope metadata and declared capabilities. Unique sender syntax is validated, and resolution fails closed when credentials, process identity, session metadata or an unambiguous installed application cannot be established. The OS resolver is explicitly required to defend against PID reuse.

This is still a contract/orchestration layer. The real D-Bus adapter, bus-daemon credential query, pidfd/process-instance verification, Flatpak/systemd-scope resolver and session lifecycle integration are not implemented. The broker must not be exposed over IPC until these adapters are connected. No tests, formatting, build, cargo check, CI or ISO build were run.


## Permission session lifecycle — 7 December 2026

The broker contract now includes an authenticated `end_session` operation. The orchestration service removes session-scoped grants only for the authenticated application's own identity and session ID; persistent grants remain untouched. The D-Bus identity resolver also rejects empty, oversized or control-character-containing session identifiers and documents that the OS resolver must verify the process belongs to the active user session.

The API hook is present, but it is not yet connected to logind/systemd session events. A concrete repository adapter must implement session cleanup transactionally. No tests, formatting, build, cargo check, CI or ISO build were run.


**Capture permission adapter — 7 December 2026**

The application API now includes `AuthorizedCaptureProvider`, which checks the caller's current screen-capture grant before authorizing a screenshot or recording. Recording requests additionally check system-audio and microphone capabilities independently; a combined recording requires both grants. The adapter returns the capture core's narrow permission value and denies access when the broker cannot confirm a grant. The desktop API now depends on the backend-independent `aurea-capture` contracts.

The capture lifecycle now has a distinct `Revoked` terminal state. `AuthorizedCaptureProvider::revalidate_session_for` re-checks every required grant during an active session; if a grant is missing, expired or cannot be confirmed, it marks the session revoked and calls the injected `CaptureSourceController` to stop and release screen/audio sources. The capture worker must invoke this check before accepting frame/audio batches, and the concrete source controller/backend still needs implementation. This is an API-level lifecycle bridge, not yet a running capture service. No tests, formatting, build, cargo check, CI or ISO build were run.


**Capture revocation lifecycle — 7 December 2026**

The capture core now distinguishes permission revocation from user cancellation and generic failure. `CaptureCoordinator::revoke_authorization` transitions an active, non-finalizing session to the terminal `Revoked` state. The desktop API exports `CaptureSourceController` and adds `AuthorizedCaptureProvider::revalidate_session_for`: it checks the screen grant and the requested audio grants again, fails closed on broker errors, marks the session revoked and synchronously delegates source shutdown. A source controller must close the screen/audio streams and release their handles before returning.

This creates the authorization-to-lifecycle contract, but there is not yet a concrete PipeWire/compositor source controller or active capture worker invoking revalidation for each frame/audio batch. Revocation therefore becomes effective only when the future capture service wires these contracts into its runtime. No tests, formatting, build, cargo check, CI or ISO build were run.


**Capture runtime orchestration — 7 December 2026**

The `aurea-capture` crate now provides a backend-independent `CaptureRuntime` that sequences one interactive capture session and delegates source operations through the shared `CaptureSourceController` contract. It coordinates begin, grant application, source startup, pause, resume, stop/finalization, cancellation and permission revocation. Failed source startup triggers cleanup; source shutdown failures are surfaced rather than silently treated as success. The source adapter contract is shared with `aurea-desktop-api`, including typed source errors.

This is orchestration code only. No concrete compositor frame source, PipeWire audio source, worker thread/task, PNG/video output, shell recording indicator or portal service is implemented or wired. No tests, formatting, build, cargo check, CI or ISO build were run.


**Bounded capture worker pump — 7 December 2026**

The capture core now includes a caller-driven frame worker pump. It revalidates the session through an injected authorization gate before each batch, transfers frames in queue order to an injected sink, and processes no more than a configured number per pass. Authorization loss stops the pump distinctly from adapter or sink failure; remaining queued frames are retained when a sink fails. The pump does not create threads or block waiting for frames: a future capture service must schedule it on a dedicated worker and connect the permission-aware application adapter and real output pipeline. No tests, formatting, build, cargo check, CI or ISO build were run.


**Broker-backed capture worker authorization — 7 December 2026**

The desktop API now provides `BrokerCaptureBatchAuthorizer`, which rechecks the exact screen/audio capabilities selected by a capture request before each worker batch. Missing grants or broker failures cause source shutdown to be requested before the worker can accept more frames. The capture service still must synchronize an authorization-denied worker state with the session coordinator's `Revoked` state and stop scheduling batches; a failed source shutdown must remain fail-closed and be retried. No concrete compositor/PipeWire source, daemon scheduling, output sink, tests, formatting, build, cargo check, CI or ISO build are claimed.


**Session-bound frame ingress — 7 December 2026**

The capture core now has a bounded `CaptureFrameInbox` shared by frame producers and the worker. Producers submit only against the exact session ID and use try-lock access; contention, full queues, closed sessions and wrong-session submissions are rejected without waiting. The worker processes the same inbox with non-blocking access and closes it atomically under the queue lock whenever authorization or sink failure stops processing. The desktop API re-exports the renderer-neutral handoff types for a future compositor adapter. The active Smithay renderer is not yet wired to a capture-owned target or readback path. No tests, formatting, build, cargo check, CI or ISO build were run.


The worker's explicit stop operation closes the session inbox only after its queued frames have been delivered. Pending frames or lock contention make shutdown retryable rather than falsely reporting completion while work remains or producers may still enqueue.

**Compositor capture handoff — 7 December 2026**

The compositor now exposes `CompositorCapturePublisher`, a small session-scoped CPU-frame delivery adapter over the desktop API's bounded `CaptureFrameInbox`. It accepts only fully-owned `CaptureFrame` values, binds publication to the inbox's exact session ID and surfaces backpressure/closed/contention outcomes without waiting for the encoder. The adapter does not read GPU memory or claim to capture the final scene. The active Smithay GLES2/EGL renderer still has no capture-owned target or asynchronous readback path, and the publisher is not wired into `render_output`. The capture architecture documents have been corrected to describe the active Smithay/GBM/KMS ownership model rather than the removed historical renderer design. No tests, formatting, build, cargo check, CI or ISO build were run.

**Smithay GLES capture target design — 7 December 2026**

Inspected the pinned Smithay 0.7.0 renderer API and the active AureaOS GLES/DRM path. Smithay provides `Offscreen<GlesRenderbuffer>`, `Offscreen<GlesTexture>` and `ExportMem` framebuffer/texture copy-and-map interfaces. Those interfaces establish a viable offscreen correctness prototype, but do not by themselves establish asynchronous readback. `GlesRenderer` is thread-affine (`!Send`, `!Sync`), so moving renderer calls to a worker thread is not a valid workaround. Added `docs/architecture/SMITHAY-GLES-CAPTURE-DESIGN.md` with the target, scene reuse, sync/readback and lifecycle design. Added `gles/capture_budget.rs` with checked dimension arithmetic and per-output target-count/byte admission policy. This is not yet a GPU target allocator or pixel capture implementation. No tests, formatting, build, cargo check, CI or ISO build were run.

**Shared GLES scene preparation — 7 December 2026**

Extracted the active Smithay output's ordered render-element preparation into `components/aurea-compositor/src/drm/smithay_output/scene.rs`. The physical output path now calls this helper and then continues through the unchanged Smithay `DrmCompositor` KMS submission lifecycle. The shared helper preserves application surfaces, desktop artwork, Launcher, Dock, context menu, panels, workspace transitions/OSD, drag previews, tab strips, window captions, cursor, wallpaper and display-color overlay ordering. It returns renderer-local elements without queuing a KMS frame, creating a clean seam for a future capture-owned offscreen target. It does not yet allocate or render to that target and produces no captured pixels. No tests, formatting, build, cargo check, CI or ISO build were run.


**Smithay offscreen target allocation — 7 December 2026**

The GLES capture path now has its first concrete GPU allocation boundary: `gles/capture_target.rs` creates a Smithay 0.7.0 `GlesRenderbuffer` through the active renderer's `Offscreen::create_buffer`, using the explicitly supported `Abgr8888`/RGBA8 four-byte format. Geometry is checked for zero dimensions, multiplication overflow and Smithay's signed-size range before the allocation call. The target retains the renderer-local Smithay resource and is documented as compositor-thread-affine; it is not sent to capture workers. The constructor requires its caller to reserve budget first, but a stateful per-output pool, reservation lease/rollback automation, offscreen scene rendering and readback are still outstanding. This is GPU target allocation only, not screenshot or recording functionality. No tests, formatting, build, cargo check, CI or ISO build were run.


**Bounded Smithay capture target pool — 7 December 2026**

Added `gles/capture_target_pool.rs` to own reusable offscreen targets per output. It reuses exact-size targets, checks both target-count and aggregate-byte budgets before allocation, and keeps accounting tied to successfully allocated renderbuffers. The pool does not silently evict or resize GPU resources: when a resolution change cannot fit, the owner must retire and recreate the pool at a safe lifecycle boundary. This avoids pretending that dropping a target is equivalent to completion of outstanding GPU work. A production lease/fence-based retirement mechanism, shared-scene offscreen rendering and pixel readback remain outstanding. No tests, formatting, build, cargo check, CI or ISO build were run.


**Smithay offscreen scene rendering — 7 December 2026**

Added `gles/capture_render.rs` as a separate responsibility. It binds a leased Smithay `GlesRenderbuffer`, validates that its dimensions exactly match the requested physical output size, clears the full target, draws the caller-supplied ordered Smithay render-element list at the output scale, and waits for Smithay's frame synchronization before returning. The target exposes a narrowly scoped mutable renderbuffer borrow for Smithay's `Bind` API. The helper is registered in the GLES module and the capture design now records its ownership and synchronization boundary. This is an offscreen scene-rendering primitive only: `SmithayDrmOutput` does not yet invoke it, there is no active-session gating or per-output pool ownership in the render loop, and no pixels are read back or delivered to the capture inbox. No tests, formatting, build, cargo check, CI or ISO build were run.


**Per-output GLES capture owner — 7 December 2026**

Added `gles/capture_output.rs`, a small output-local adapter that owns one bounded `GlesCaptureTargetPool`. Its explicit render operation obtains or reuses the exact-size target, draws the supplied shared Smithay element list through `capture_render.rs`, and returns the target identifier for a subsequent readback stage. The adapter does not start capture on construction; callers are responsible for invoking it only after session authorization. Corrected the offscreen renderer to use Smithay 0.7.0's documented `backend::renderer::utils::draw_render_elements` helper and to finish the frame then wait on the returned sync point through `Renderer::wait`. The adapter is registered but is not yet wired into `SmithayDrmOutput` or the active output loop. No pixels are read back or published. No tests, formatting, build, cargo check, CI or ISO build were run.


**Synchronous GLES screenshot readback prototype — 7 December 2026**

Added `gles/capture_readback.rs` and connected it to the per-output capture owner. The prototype rebinds the dedicated offscreen renderbuffer, uses Smithay 0.7.0 `ExportMem::copy_framebuffer` with `Abgr8888`/RGBA8, maps the pixel-pack buffer, checks the returned format and exact byte length, guards the signed size arithmetic used inside Smithay, and normalizes the vertically flipped mapping into top-to-bottom rows. The resulting owned pixels can be converted into the renderer-independent `CaptureFrame` with a caller-supplied monotonic timestamp. This is a synchronous screenshot/correctness path only: the PBO map may block, it is not wired into the active DRM output loop, and it must not be used for continuous recording. Also corrected the offscreen element renderer to draw the ordered list directly through Smithay's `RenderElement::draw` contract in reverse order, matching Smithay's own DRM composition behavior. No tests, formatting, build, cargo check, CI or ISO build were run.

**One-shot Smithay GLES screenshot operation — 7 December 2026**

Extended `GlesCaptureOutput` with an explicit `capture_frame` operation. It acquires/reuses a budgeted offscreen target, renders the already-prepared ordered scene, waits for Smithay's render synchronization, performs the synchronous RGBA8 readback and returns an owned, renderer-independent `CaptureFrame` with the supplied monotonic timestamp. The method is deliberately caller-driven: it is not called by the normal DRM frame loop, does not bypass permission checks, and requires the caller to verify the active session authorization and submit the result to that session's bounded inbox. Since pixel mapping may block, this remains a screenshot/correctness primitive and is not suitable for continuous recording. Updated the Smithay capture design document to reflect the implemented path and the remaining session/output-loop wiring. No tests, formatting, build, cargo check, CI or ISO build were run.


**Authorization-checked Smithay output screenshot adapter — 7 December 2026**

Added a separate DRM output capture adapter. It accepts only explicit screenshot requests targeting a display, checks the authenticated application's current screen-capture grant through AuthorizedCaptureProvider, prepares the same ordered GLES scene used by normal presentation, then renders and reads the scene through the output-local bounded offscreen target. Capture is not enabled by the normal DRM frame loop, and the synchronous mapping remains unsuitable for continuous recording.

The adapter deliberately leaves display-ID routing, session association, bounded-inbox publication and screenshot completion to the capture service. Window/region cropping, portal UI, PNG encoding, PipeWire audio and recording-grade asynchronous readback remain outstanding. The application API now re-exports the renderer-neutral capture request and timestamp types needed by this integration. No tests, formatting, build, cargo check, CI or ISO build were run.

**Manual tiling divider resize — 7 December 2026:** the compositor's manual split-divider grab now resolves the first two tile-order windows on the output under the pointer instead of requiring exactly two tiled windows in the entire active workspace. This keeps divider resizing available when unrelated tiled windows are present on other monitors and when the current output contains a larger master/stack layout. The workspace's configured primary split ratio remains the shared control, so resizing the master divider reflows that output and any other output using the same workspace settings. This is a source change only; no tests, formatting, build, cargo check, CI or ISO build were run.

**Tab-group drag detachment — 7 December 2026:** setting a managed toplevel to floating now detaches that surface from its active-workspace tab group before changing its tiling state. The remaining members keep their group; when fewer than two remain, the group is dissolved and its remaining member becomes a normal independent window. This prevents a dragged tab from remaining the group's active member while simultaneously being excluded from the tiling list. This source-only change has not been built or tested.

**Tab-group lifecycle — 7 December 2026:** minimizing the active tab now promotes another mapped, non-minimized member of the same workspace group when available, preserving the group's visible tile. Moving a tab to another workspace now removes only that member and preserves the remaining group; if fewer than two members remain, the group is dissolved. A moved active tab promotes a remaining member. These changes cover compositor-managed minimize and workspace-move transitions; no build or runtime validation has been performed.

**Tab-group close/unmap cleanup — 7 December 2026:** tab-group pruning now runs during Wayland surface commits as well as client-disconnection cleanup, so an unmapped or destroyed toplevel is removed without waiting for its client to disconnect. Groups with fewer than two live mapped members are dissolved, and when the active member disappears the compositor promotes a remaining non-minimized member when possible (falling back to a live minimized member only when necessary). Pruning reports whether compositor state changed so unchanged surface commits trigger a retile only when needed. Source changes only; no formatting, tests, build, cargo check, CI or ISO build have been run.

**Tab-group close and focus reconciliation — 7 December 2026:** when a toplevel unmaps, the compositor now prunes tab membership before selecting the next keyboard focus, avoiding a stale active-tab reference that could leave the remaining group members unfocused. Client-disconnection cleanup now also retile/re-focuses the active workspace when dead toplevel records or tab groups are removed, then refreshes pointer focus and output membership. Close remains an XDG close request: the client controls its shutdown, and compositor cleanup follows the resulting unmap/destruction rather than forcibly destroying client-owned Wayland resources. Source changes only; no formatting, tests, build, cargo check, CI or ISO build have been run.

**Windows 11-style Snap interaction specification — 7 December 2026:** the Human Interfaces specification now treats Snap as a placement interaction rather than a global tiling mode. It defines a shared Snap Layout picker (`Super+Z` and Maximize-button hover), top-edge Snap Bar, edge/corner drag previews, opt-in Snap Assist, shared-divider resizing, recoverable Snap groups, drag-out detachment to Floating, and `Super+D` show/restore desktop behavior. The proposed Precision Touchpad mapping follows Windows conventions: three-finger horizontal app switching, three-finger up Overview, three-finger down Show Desktop, and four-finger horizontal workspace switching. Existing gesture routing is explicitly marked for migration only alongside implementation and regression tests; current three-finger workspace/Overview/App Exposé behavior is not silently redefined. This is a specification change, not a claim that these interactions are implemented.

**Snap preset geometry correction — 8 December 2026:** the three-card Snap Bar presets now have distinct primary zones: TwoColumns uses a half-width leading column, ThreeAreas uses a two-thirds-width leading column (leaving room for two stacked secondary areas), and FourAreas uses the upper-left quadrant. The prior TwoColumns/ThreeAreas geometry collision is removed. This source change has not been formatted, tested or built.

**Snap Assist offer model — 8 December 2026:** `tiling::snap_layout::SnapLayoutPreset::zones` exposes every zone for the two-column, three-area and four-area presets in visual order, with consistent gaps and the primary zone first. The isolated `tiling::snap_assist` module now builds a pure `SnapAssistOffer`: it filters substantially occupied zones, excludes the window that initiated Snap, and retains candidate window IDs whose supplied bounds intersect the selected output. The caller must still supply an already-filtered set of visible, mapped, non-minimized windows from the active workspace and selected output. The compositor now captures visible, mapped, non-minimized active-workspace toplevels after a successful Snap Bar placement, filters candidates to the selected output, retains the offer with its Wayland surface handles and requested snap geometry, and exposes guarded keyboard and pointer selection. Arrow keys move between zones and candidates, Enter applies the focused placement, Escape dismisses the offer, clicking a free zone changes the destination, clicking a candidate applies it, and switching workspace clears the offer. The GLES scene now draws translucent free-zone highlights and candidate-window outlines on the owning output. This is a first visual/input layer: candidate titles are now taken from the immutable window-chrome snapshot by stable Wayland surface identity (not approximate geometry) and drawn as compact Fluent-style title plates above the candidate windows, with bounded per-renderer texture/snapshot retention. Bounded SHM application thumbnails are now shown below each title strip, constrained to the candidate window's actual bounds and a 160×90 maximum, with stable Wayland surface IDs and renderer/snapshot cache retention scoped to the active offer. A primary click outside all offered zones/windows now dismisses the chooser so it cannot leave an invisible input grab over the desktop. DMA-BUF-only windows remain without thumbnails until a safe renderer-side capture path is available. A dedicated top-level chooser layout, richer keyboard focus indicators, and final visual polish remain. No formatting, tests, build, cargo check, CI or ISO build have been run. The same module now provides `SnapAssistSelection`, a small UI-independent focus model with wraparound navigation across zones and candidate windows, plus a checked resolver that returns the selected window ID and destination rectangle. This defines the keyboard/pointer selection contract without prematurely coupling it to a renderer or Wayland input route.

**Snap Bar drag integration and localized card artwork — updated 12 December 2026:** the top-edge move-grab path creates an output-local six-card Snap Bar while an active window drag reaches the top snap band. Card hit-testing selects one of the six presets, and release applies the matching primary zone using the same geometry as the miniature diagram; dropping outside a card retains ordinary top-edge snap behavior. The shared rounded floating surface, hover highlight and entrance animation remain part of the GLES2 drag preview. Card captions now resolve through the shared `aurea-human-interfaces::localization::SettingsText` catalog in Italian, US English, German, French, Spanish and Portuguese, with UK English using the existing US English fallback. The compositor no longer embeds Italian user-visible strings in the Snap Bar model. GLES2 renders theme-aware captions in a reserved strip beneath each miniature diagram. Separate full-description localization keys are available for assistive technology and keyboard help, but the complete keyboard/focus interaction path remains outstanding. No formatting, build, tests, CI, ISO or physical-hardware validation has been run.

**Next Snap implementation sequence:** the `Super+Z` picker, Maximize-hover entry point, explicit single-window primary-zone placement and six-preset drag Snap Bar are connected. The Snap Bar renders shared-surface miniature diagrams and localized card captions, tracks pointer selection and applies the matching primary zone without changing workspace tiling policy. During an active drag, Left/Right move keyboard focus across the current row and Up/Down move to the corresponding card in the other row; the selected card uses the same prominent Fluent-blue fill and border as pointer hover, and the renderer is explicitly scheduled after each key action. Keyboard selection is committed by releasing the active drag over the focused card; this preserves the existing pointer-grab ownership and does not invent a separate placement path. The standalone picker now owns keyboard input while visible: Left/Right move within each row, Up/Down move between rows, Enter/Space applies the focused primary zone, and Escape dismisses without changing the window. The selected card is carried through the immutable render scene and receives a Fluent-accent frame/fill; its artwork cache revision follows focus changes. Screen-reader exposure of the full descriptions remains outstanding. Remaining Snap work: (1) connect the localized full descriptions to a platform accessibility announcement path; (2) complete the dedicated Snap Assist chooser surface and its final focus/selection polish, while continuing to fill only explicitly selected free zones; (3) recoverable multi-window Snap groups and group activation; (4) `Super+D` show/restore desktop with safe restoration of prior minimized/visible states; (5) migrate gesture mappings and add the three-finger application switcher only alongside the corresponding action path and regression tests. Preserve existing per-workspace Automatic/Manual/Floating policies and keep automatic tiling opt-in.


### KMS output fault isolation — 7 December 2026

When a Smithay presenter does not receive its matching CRTC VBlank within the bounded frame window, the compositor now attempts to disable the affected output and roll back any staged KMS mode batch. Only after both operations succeed does it remove that output from the Smithay presenter registry, Wayland output registry and public display inventory, recenter the pointer, and request frames for remaining outputs. This avoids turning a recoverable single-output timeout into an unconditional compositor shutdown. If output disable, KMS rollback or inventory reconciliation fails, the error remains fatal and dependent presenter resources are retained rather than released unsafely. This is a source-level lifecycle improvement; hardware behavior remains to be validated on Fedora before the next ISO.


### Pointer-grab cancellation on workspace changes — 7 December 2026

Window-move and manual-divider resize grabs now capture the workspace in which they began. If the active workspace changes before the pointer gesture ends, the grab cancels its preview and pending move state, stops applying geometry updates, and consumes the matching primary-button release instead of replaying the held click to a surface on the newly visible workspace. Cancelled grabs also stop forwarding pointer focus to the old workspace's surface. This closes a cross-workspace input leak without forcibly replacing Smithay's active grab mid-event. Source changes only; formatting, tests, build, cargo check, CI and ISO validation remain deferred to the consolidated Fedora 45 validation pass.

### Ripristino delle schede minimizzate — 7 dicembre 2026

- Il ripristino di una finestra minimizzata in un gruppo di schede verifica che il membro attivo sia ancora visibile.
- Se il gruppo non ha più alcun membro visibile, la finestra ripristinata diventa la scheda attiva; se esiste già una scheda visibile, la selezione dell'utente viene preservata.
- Verifica di compilazione e test rimandati al blocco consolidato su Fedora 45.

### Integrità dei gruppi di schede — 7 dicembre 2026

- La creazione e l'estensione dei gruppi di schede rifiutano ora finestre minimizzate, oltre a richiedere superfici vive, mappate, non flottanti e appartenenti al workspace attivo.
- Questo impedisce che una finestra rappresentata nel Dock venga inserita in un gruppo visibile prima del ripristino esplicito.
- Verifica di compilazione e test rimandati al blocco consolidato su Fedora 45.


**Snap Assist candidate lifecycle — 8 December 2026:** an open offer is now reconciled after Wayland surface commits and tab-group pruning. Unmapped, destroyed, or no-longer-visible candidates are removed from the offer; surviving candidates have their current geometry refreshed so pointer hit targets and placement never rely on stale bounds. Selection restarts on the first remaining candidate, and the panel closes automatically when no actionable candidate/zone pair remains. A workspace mismatch also closes the offer. This is a source change only; formatting, tests, build, cargo check, CI and ISO validation remain intentionally deferred until the consolidated Fedora pull.


**Snap Assist candidate grid — 12 December 2026:** candidate previews are no longer anchored to the source windows' top-left corners. The compositor calculates a centered, bottom-aligned grid within the owning output, using fixed card dimensions and spacing so overlapping source windows cannot obscure one another. Pointer hit regions now use those same calculated card rectangles, while the actual window geometry remains untouched for placement. A geometry test covers bounds and pairwise non-overlap; it has been added but not run. No build or hardware validation has been run.

**Snap Assist candidate card alignment — 12 December 2026:** candidate title plates and live thumbnails now share the same 160-logical-pixel maximum width. The title hit region follows the same shared constant, keeping visual bounds and pointer selection aligned; the selected Fluent title state and rounded thumbnail backing now read as one compact card. No build, test or hardware validation has been run.

**Snap Assist visual guidance surface — 12 December 2026:** Snap Assist now has a dedicated, theme-aware floating instruction plate at the top center of its owning output. It explains the purpose of the chooser in the active UI language and uses the same elevated-surface, semantic accent and text tokens as the desktop. The artwork cache is keyed by locale and theme and is released when the chooser closes. This is a source-only implementation; no build, test or hardware validation has been run.

**Snap Assist artwork lifecycle cleanup — 12 December 2026:** when the chooser closes, the renderer now releases cached thumbnail-frame snapshots alongside candidate thumbnails and title plates. This keeps the retained artwork scoped to the active offer and prevents frame snapshots from accumulating across repeated Snap Assist sessions. Source-only correction; no build or tests run.

**Snap Assist localized fallback labels — 12 December 2026:** when a client window has no usable title, the chooser now resolves the neutral “Untitled window” label through the active AureaOS locale rather than embedding Italian in the render scene. The shared localization catalog supplies Italian, English, German, French, Spanish and Portuguese strings; UK English follows the existing US English fallback. The catalog coverage test includes the new message. No tests or build were run.

**Snap and drag accent theme consistency — 12 December 2026:** the shared GLES overlay texture used by both window-drag previews and Snap Assist now resolves `PrimaryAccent` from the Human Interfaces semantic color tokens for the active light/dark scheme. Its renderer-local cache is invalidated when the desktop theme changes, so zone fills, selected-window outlines and drag targets stay aligned with the rest of the AureaOS interface instead of retaining a hard-coded blue. This is a source change only; formatting, build, tests, CI and physical-hardware validation remain part of the consolidated Fedora 45 pass.

**Snap Assist workspace transition safety — 8 December 2026:** workspace switching now preserves an open Snap Assist offer when the window manager rejects the requested transition, and clears it only after the workspace change succeeds. Moving a proposed toplevel to another workspace immediately reconciles the offer, removing that candidate or dismissing the panel when no valid choices remain. Source changes only; consolidated Fedora validation remains deferred until pull.


**Snap Assist output lifecycle — 8 December 2026:** after a successful transactional output reconciliation, the compositor now checks whether an enabled output still has the exact logical rectangle that owns the open offer. If the monitor is unplugged, disabled, or its logical geometry changes, Snap Assist is dismissed and surviving outputs are scheduled for redraw. Failed output publication keeps the previous topology and does not invalidate the offer. This source-only change has not been built or tested; Fedora validation remains scheduled after pull.


**Snap Assist window-state reconciliation — 8 December 2026:** minimize, maximize/restore, explicit compositor resize, tab activation and tab detachment now reconcile an open offer immediately. This refreshes live candidate bounds after geometry changes and removes candidates that cease to be visible when a tab is switched or a window is minimized. The offer does not silently re-add newly visible windows after it was created, keeping its candidate set stable for the duration of the interaction. Source changes only; no formatting, tests, build, cargo check, CI or ISO run has been performed.


**Snap Assist post-layout geometry consistency — 8 December 2026:** candidate reconciliation now runs after the final retile operation for minimize/restore, maximize/restore, active-workspace tiling preference changes, layout order swaps, tab-group creation/addition/detachment, and tab activation. This ordering matters because reconciliation must observe the geometry and visibility that will actually be rendered, not the pre-retile state. Source review only; the consolidated Fedora validation remains deferred.


**Divider resize scheduling refinement — 8 December 2026:** manual split resizing now treats repeated pointer samples that resolve to the already active per-mille ratio as no-op updates. This prevents duplicate settings revisions, repeated retile/XDG configure work, and redundant frame scheduling while the pointer remains within the same effective split position. The resize grab now relies on the workspace tiling update as the single owner of retile and redraw scheduling. This is a source-level change only; no tests, formatting, build, CI, QEMU or ISO run was performed.


**Divider resize output-lifecycle guard — 8 December 2026:** a divider-resize grab now retains the transient `OutputId` that owned the divider, alongside its original logical bounds. Before applying each pointer update it verifies that the same output remains enabled and still has the same logical rectangle. If the monitor is unplugged, replaced, disabled, or its logical geometry changes, the grab is cancelled and its compositor-owned resize state is released; a different monitor with coincidentally identical bounds cannot inherit the old grab. The check is intentionally scoped to divider resize; ordinary window move continues to recompute its snap target against the current output inventory on each motion. Source-only change; no tests/build/CI/ISO run.


**Snap Assist output identity guard — 8 December 2026:** an offer now retains the transient `OutputId` of the display that owns it, not just its logical rectangle. Output reconciliation dismisses the offer unless that exact ID remains enabled with the same logical bounds; selecting a candidate revalidates the same identity before applying geometry. When opening an offer, identical logical rectangles across multiple enabled outputs are treated as ambiguous and the offer is not created. This prevents a different monitor with matching coordinates from inheriting stale Snap Assist state. Source-only change; consolidated Fedora validation remains deferred.


**Idempotent floating transitions — 8 December 2026:** `WindowMoveGrab` can request floating mode on every pointer sample after the drag threshold. `WindowManager::set_toplevel_floating` now resolves the managed window first and returns successfully when the requested state is already active. Tab-group detachment therefore occurs only on the actual tiled-to-floating transition, not repeatedly during subsequent motion; floating-to-tiled transitions remain explicit and unchanged. Maximized windows continue to be excluded from tiling through their saved restore geometry, preserving their pre-maximize tiled/floating state. Source-only change; consolidated Fedora validation remains deferred.


**Idempotent minimize transition — 8 December 2026:** `WindowManager::minimize_toplevel` now rejects a second minimize request for a surface that is already minimized. This prevents duplicate compositor-level retile, Snap Assist reconciliation, focus handoff and redraw work from being triggered by repeated Dock/window actions. The existing active-tab promotion and restore behavior remain unchanged; restoring a maximized window still preserves its saved maximize geometry and remains excluded from tiling until explicitly restored from maximize. Source-only change; no tests/build/CI/ISO run.


**Maximize lifecycle guards — 8 December 2026:** `WindowManager::maximize_toplevel` now rejects minimized windows and repeated maximize requests, preventing hidden windows from receiving new maximize configures and preserving the original restore geometry as the single source of truth. `restore_maximized_toplevel` now accepts only a mapped, non-minimized window in the active workspace. A minimized maximized window therefore remains minimized with its saved pre-maximize geometry intact; restoring it from the Dock does not implicitly undo maximization, and the explicit maximize/restore action can run only once it is visible again. Source-only change; consolidated Fedora validation remains deferred.


**Initial persisted tiling preferences — 8 December 2026:** `AureaCompositor::new` invokes `sync_tiling_settings()` immediately after construction. The first implementation of this call still inherited the revision-equality early return; the follow-up fix below adds an explicit initialization flag so the initial four-workspace snapshot is now actually imported. Startup behavior remains pending consolidated Fedora validation.


**Persisted tiling preference initialization and activation — 8 December 2026:** static review found that calling `sync_tiling_settings()` from the constructor was not sufficient by itself: both revision counters were initialized from the live controller, so the first sync still returned early. `AureaCompositor` now tracks whether the initial snapshot has actually been imported, forcing exactly one initial application even when revisions already match. The same review found that an Automatic Tiling toggle changed the active workspace config but the sync path only re-tiled for layout-controller revision changes; it now retiles whenever the effective active-workspace config changes. A Snap-only preference change leaves tiling untouched, and disabling Automatic resolves the effective mode to Floating without rearranging existing windows. No build/tests were run; verify startup and live toggle behavior in the consolidated Fedora session.

**Dock/work-area policy decision — 8 December 2026:** the current Dock is a floating compositor overlay, rendered above application surfaces, and the product interaction requirement is that windows may extend to the screen edge beneath it. Therefore the present tiling and Snap geometry intentionally use full logical output bounds rather than subtracting the Dock rectangle. Copilot correctly identified that the broader desktop specification calls for reserved work areas, but introducing a permanent Dock exclusion now would conflict with the chosen floating/overlay behavior and could cause layout jumps in AutoHide/Intelligent modes. A future explicit exclusive-zone contract for panels or docks that opt into reserving space must be shared by maximize, tiling and Snap; it is not inferred from visibility or artwork geometry.

**Snap Assist lifecycle review — 8 December 2026:** candidate reconciliation uses `visible_toplevels_with_location()`, which filters unmapped, minimized, inactive-workspace and inactive-tab surfaces. Before commit, selection rechecks the active workspace, the same enabled `OutputId` and its geometry, current visibility, and intersection with the owning output. No extra lifecycle patch was justified by this static review. Snap Bar remains pointer-driven during pointer drag; Snap Assist itself already supports arrow-key navigation, Enter/Space commit and Escape dismissal. Hardware/client interaction remains unverified.


**Emoji color and animation pipeline — implementation progress, 9 December 2026:** `aurea-media` provides bounded APNG/WebP frame decoding with frame durations, loop metadata, dimension/pixel/output limits and a 120-frame ceiling; decoding runs on a dedicated bounded worker. The compositor now has a FreeType-backed Noto Color Emoji adapter: Rustybuzz shapes complete emoji runs, FreeType loads glyph IDs with `FT_LOAD_COLOR | FT_LOAD_RENDER`, and the existing premultiplied-BGRA compositor blends the bitmap without grayscale conversion. `draw_ui_text` dispatches Unicode emoji grapheme runs to this adapter while ordinary text remains on Fontdue. This also reaches existing compositor-owned text artwork such as native window captions. The FreeType dependency is pinned at `0.38.0`; its development headers are build-time-only and removed from the Live image. The previous color/animation primitives remain: APNG/WebP animation timeline, bounded 16-entry cache, straight-RGBA frame compositing and coalesced redraw deadlines. The media decoder now also supports GIF with the same frame, dimension, pixel, aggregate-output and worker-queue limits. The compositor animation cache/facade has been generalized from emoji-only naming to animated media so it can own GIF and animated sticker sequences as well as future animated emoji assets. The official media registry now approves transparent PNG/static WebP stickers and animated GIF/APNG/WebP stickers for chat and application UI, while explicitly keeping animated wallpaper disabled; TGS/Lottie and WebM sticker containers remain deferred. The compositor now owns the animated-media renderer lazily: the bounded decode worker is created only on the first request, and compositor APIs expose request, visible-canvas draw, removal and non-blocking result collection. The Calloop loop polls completed decodes after dispatch and shortens its wait to the earliest scheduled visible-frame deadline; it does not run a permanent 16 ms animation poll. A draw call is responsible for registering a deadline, and the compositor now exposes an explicit visibility switch that cancels pending redraws while retaining decoded frames for hidden surfaces; showing an asset again requires a fresh visible draw. This avoids background autoplay and avoids discarding reusable decoded pixels when a surface is temporarily hidden. This establishes the compositor/event-loop lifecycle, but no first-party UI or application surface currently calls the request/draw API; animated emoji and stickers are therefore not yet visible product features. Static sticker presentation still needs an application-owned surface integration. The initial Fedora 45 dependency check compiled the pre-renderer dependency state successfully. A later source check caught one integer-to-float conversion error in the new adapter, which has been corrected; the temporary dependency workflow was removed to avoid recurring validation runs. The latest adapter correction has not been compiled or hardware-validated.

### Shared visual materials — native window chrome integration, 8 December 2026

The GLES window-caption renderer now consumes the canonical Human Interfaces tokens for its Light/Dark panel surface, subtle divider, title text and Fluent control glyphs. Theme changes invalidate and rebuild renderer-local caption textures as one group, preventing mixed-theme title bars. The active theme is read from the immutable render scene; the compositor does not guess it from time or wallpaper.

This is the first native renderer integration, not the completion of the full materials pipeline. Rounded window clipping, compositor-rendered elevation shadows, backdrop sampling/blur and direct material integration in Launcher, Dock and all panels remain follow-up work. The shell-owned Dock presentation continues to supply its resolved material snapshot. No build or test run was performed for this checkpoint.


**Emoji and sticker asset acquisition — planned for 11–12 December 2026:** the next asset-import session will prioritize the official Google Noto ecosystem already used by AureaOS: Noto Color Emoji font assets (SIL Open Font License 1.1), Noto Emoji SVG/PNG artwork (Apache License 2.0, retaining notices), and the official Animated Noto Emoji collection where individual assets and their CC BY 4.0 attribution can be preserved. The import must include the applicable license texts, upstream source/version metadata and per-asset attribution; font licensing must not be assumed to cover separate artwork. Gboard/Emoji Kitchen content and arbitrary GIF catalogs are excluded unless their individual redistribution rights are verified. Animated media will use the existing bounded GIF/APNG/WebP decoder and visible-surface scheduling; importing assets alone does not make them visible until the Emoji Picker/application consumer is connected.

**Private Shell input-method capability — 9 December 2026:** the compositor now creates a connected Unix-domain socket pair during Wayland server construction. Its compositor endpoint is inserted directly into the server display, and the resulting exact Wayland ClientId is the only identity admitted by the closed-by-default input-method-v2 global filter. The matching Shell endpoint is transferred once through the compositor service contract and retained for the session; it is never published on the public Wayland listening socket. Both endpoints share the normal disconnected-client lifecycle tracking. This establishes the private transport and capability handoff, but the Shell-side Wayland client, input-method-v2 binding/dispatch, focus activation, selected-text commit and shutdown cleanup are still outstanding. No build, formatting, tests, CI, ISO or hardware validation has been run for this change.

**Trusted input-method handoff failure cleanup — 9 December 2026:** Shell startup now handles a closed capability channel explicitly: it requests compositor shutdown, releases the startup gate and joins the compositor worker before returning an initialization error. This avoids silently detaching the compositor thread if the one-shot private connection cannot be transferred. The Shell currently retains the received stream for the session; protocol binding and text commits remain the next implementation stage. No build, formatting, tests, CI, ISO or hardware validation has been run.

**Native Shell input-method client and first Emoji Picker insertion path — 9 December 2026:** aurea-shell now depends on the Wayland client bindings and the input-method-unstable-v2 client protocol. It connects only through the private UnixStream capability handed over by the compositor, binds the advertised seat and trusted input-method manager, and dispatches activate/deactivate/done/unavailable events on a dedicated worker. Text commits are accepted only while the application text-input is active, are limited to 4000 UTF-8 bytes, use the input-method done serial, and are explicitly flushed. The Shell runtime owns the client and stops it before compositor teardown. The Emoji Picker's existing 12 visible glyphs now have pointer hit targets; selecting one sends a semantic Shell interaction that commits the glyph through the trusted input method. No synthetic key events or implicit clipboard fallback are used. Search filtering, category navigation, and recent persistence are implemented. Arrow-key result navigation, Enter activation and mouse selection share one selected-result index; visible highlight treatment, non-ASCII query input, GIF/sticker browsing and broader accessibility polish remain outstanding. This integration has not been built or exercised; no tests, CI, ISO or hardware validation are claimed.

**Emoji Picker — selezione delle varianti e anteprima — 9 dicembre 2026:** il controller condiviso mantiene separato l'indice della variante dall'indice del risultato; il cambio di query, categoria o emoji evidenziata azzera la selezione della variante. Shift+Left/Right scorre le varianti della emoji evidenziata e Shift+Enter inserisce la variante selezionata tramite il canale input-method fidato. Con il puntatore, il clic destro scorre le varianti e il clic sinistro inserisce quella attualmente selezionata; la cella evidenziata mostra anche l'anteprima del glifo scelto. La revisione della cache del pannello include entrambi gli indici, così l'anteprima viene ridisegnata quando cambia la selezione. Corretta inoltre la risoluzione della lingua nel renderer del pannello: usa il parametro `locale` della funzione, senza riferirsi a una scena esterna. Il catalogo bootstrap non contiene ancora relazioni di variante verificate: questi comandi diventeranno effettivi dopo l'importazione e generazione dai dati Unicode 18.0 ufficiali prevista per l'11–12 dicembre. Modifiche sorgente su GitHub; non sono stati eseguiti build, test, CI, ISO o prove hardware per questa tranche.

**Emoji Picker — etichette fedeli alle funzioni disponibili — 9 dicembre 2026:** il pannello non presenta più GIF e sticker come contenuti già navigabili: titolo e placeholder della ricerca dichiarano per ora soltanto Emoji. La dicitura precedente anticipava funzionalità non ancora collegate a un catalogo e a un consumer grafico. La pipeline GIF/APNG/WebP resta disponibile nel livello media/compositor, ma non viene mostrata come funzione pronta finché il picker non potrà selezionare un asset approvato, caricarlo in modo limitato e disegnarlo soltanto mentre il pannello è visibile. Nessuna risorsa animata viene inventata o caricata prima della revisione delle licenze prevista per l'11–12 dicembre.

**Emoji Picker — microcopy localizzata — 9 dicembre 2026:** placeholder della ricerca, messaggio di risultati vuoti e suggerimento dei comandi per le varianti seguono ora la lingua dell'interfaccia nelle sei lingue già supportate dal picker (italiano, inglese, tedesco, francese, spagnolo e portoghese). Le stringhe sono risolte dal locale del pannello, senza cambiare la query inserita né il catalogo. Modifica sorgente pubblicata su `main`; nessuna build o verifica runtime è stata eseguita.

**Application context-menu request contract — 11 December 2026:** the shared Desktop API now defines `ApplicationContextMenuRequest` and `ApplicationContextMenuInvocation`. Requests bind a bounded, structured `ContextMenuModel` and global anchor to an `ApplicationId` that must be resolved by trusted transport authentication; empty menus, more than 15 commands and duplicate command identities are rejected. The invocation preserves the shared `MenuCommand` identity and ContextMenu origin. This is a typed API contract only: no D-Bus endpoint, authenticated request adapter, compositor presentation channel, application reply path or end-to-end integration has been implemented. Those remain the next stages. No tests, formatting, build, cargo check, CI or ISO build were run.

**Application context-menu D-Bus protocol — 11 December 2026:** the D-Bus interface proposal now specifies `org.aureaos.Desktop1.ContextMenus1` for application-owned context-menu presentation, dismissal and command replies. The service derives caller identity from the unique message sender and trusted OS metadata, validates bounded structured command/section data, tracks request ownership and session lifetime, and returns the selected command only through a unicast signal to the exact requesting sender. Disabled or foreign commands cannot be selected; applications must revalidate targets and permissions at activation. The proposal explicitly leaves the concrete D-Bus signatures, token generator, service, unicast delivery adapter, compositor presentation and SDK binding pending. No runtime availability is claimed. No tests, formatting, build, cargo check, CI or ISO build were run.

**Context-menu D-Bus introspection contract — 11 December 2026:** added `Aurea-APIs/aurea-desktop-api/dbus/org.aureaos.Desktop1.ContextMenus1.xml` with concrete `PresentContextMenu`, `DismissContextMenu`, `ContextMenuCommandSelected` and `ContextMenuDismissed` signatures. The wire model uses bounded arrays of stable command/section IDs and enabled state; command selection/dismissal signals are required to be unicast to the unique sender that owns the request. The architecture document now records the signature and validation rules, and the API README links the introspection contract. This is still specification-only: no D-Bus binding generation, service implementation, token generator, authenticated peer adapter, signal delivery or compositor integration exists. No XML validation, tests, formatting, build, cargo check, CI or ISO build were run.

**Canonical menu wire identifiers — 11 December 2026:** added the technology-independent `aurea_desktop_api::menu_wire` mapping for every current `MenuCommand` and `ContextMenuSectionKind`. It provides exhaustive Rust-to-wire and wire-to-Rust conversion using stable lowercase snake_case IDs, independent of Debug output, enum layout and localized labels. The D-Bus architecture and API README now point adapters to this single mapping. This is a codec foundation only; it does not implement D-Bus marshalling, introspection validation, transport, or runtime service behavior. No tests, formatting, build, cargo check, CI or ISO build were run.


**Snap Assist — navigazione da tastiera allineata alla griglia visiva — 12 dicembre 2026:** la navigazione verticale delle finestre candidate segue ora le colonne effettive della griglia mostrata a schermo, invece di avanzare linearmente nell'elenco. Nelle righe finali incomplete il focus si sposta sull'ultima scheda realmente presente, senza selezionare celle inesistenti o saltare a una candidata non correlata. La navigazione orizzontale continua a cambiare la zona Snap, mentre quella verticale percorre le candidate; ogni cambiamento richiede il normale redraw del compositor e aggiorna quindi la scheda evidenziata. Aggiunta copertura sorgente per il movimento tra righe e il clamp dell'ultima riga. Modifica su `main`; test, build e verifica grafica su hardware non eseguiti.


**Snap Assist — focus visivo della scheda attiva — 12 dicembre 2026:** il frame della miniatura selezionata ora aggiunge un alone esterno tenue nel colore accent semantico e una seconda keyline interna, mantenendo superficie, ombra e angoli arrotondati condivisi con il tema Light/Dark. Il titolo conserva il proprio indicatore di selezione con check, così il focus è riconoscibile anche senza affidarsi soltanto al colore. La modifica riguarda l'artwork raster statico aggiornato a ogni redraw; una vera interpolazione temporale tra posizioni/stati non è ancora implementata e resta distinta da questo feedback visivo. Nessuna build, test o prova hardware eseguita.


**Snap Assist — anello di focus animato — 12 dicembre 2026:** aggiunta una timeline di 170 ms con easing cubic ease-out per interpolare la geometria del focus tra le schede candidate. Il renderer disegna un anello accent trasparente sulle coordinate interpolate, lasciando ferme miniature, titoli e aree di hit testing; l'artwork dedicato viene rilasciato quando l'offerta viene chiusa. Il ciclo eventi riutilizza il normale scheduling a 16 ms già previsto per le animazioni attive e termina la timeline al completamento. La preferenza di movimento ridotto non è ancora collegata a questa transizione e resta un passaggio aperto. Modifica sorgente su `main`; nessuna build, test, verifica grafica o prova hardware eseguita.


**Snap Assist reduced-motion integration — 12 December 2026:** the compositor now reads the effective reduced-motion state from the existing shared Dock motion-policy controller, which the Shell already updates through its session accessibility preference. The shared controller exposes a read-only reduced-motion query; Snap Assist skips creating focus-transition timelines when both system entrance and exit durations are zero, and its animation-frame scheduler remains inactive in that state. Ordinary motion retains the existing 170 ms eased focus-ring transition. This reuses the established shared policy rather than introducing a competing accessibility preference. Source-level integration only; no build, tests, CI, ISO or hardware validation was run.


**Snap Bar e anteprime di aggancio — integrazione del movimento ridotto — 12 dicembre 2026:** la preferenza di movimento ridotto condivisa dal controller di presentazione del Dock viene ora catturata nello snapshot immutabile della scena e applicata alle anteprime GLES durante il trascinamento. Con la preferenza attiva, il preview usa subito la propria opacità stabile e la Snap Bar compare direttamente nella sua composizione finale, senza animazione d'ingresso; il compositor non richiede frame temporali aggiuntivi per la breve transizione del preview. Con la preferenza disattiva restano invariate le transizioni Fluent da 180 ms. La geometria, il feedback di selezione e l'interazione della Snap Bar non cambiano. Modifica sorgente su `main`; build, test, CI, ISO e verifica grafica su hardware non eseguiti.


**Snap Bar — transizione del feedback hover — 12 dicembre 2026:** il cambio della scheda sotto il puntatore ora dispone di una breve transizione cubic ease-out da 140 ms: il riempimento Fluent accent e il bordo della card selezionata raggiungono progressivamente la propria intensità, mentre le altre schede mantengono la superficie attenuata. Il timestamp della selezione viene conservato tra i campioni consecutivi del puntatore quando la card resta la stessa, evitando che il movimento continuo riavvii l'animazione e impedisca al feedback di completarsi. Un cambio effettivo di card avvia una nuova transizione; la timeline è inclusa nello scheduling dei frame del drag e viene saltata integralmente con Movimento ridotto. La geometria, il hit testing e la selezione al rilascio restano invariati. Modifica sorgente su `main`; build, test, CI, ISO e verifica grafica su hardware non eseguiti.


**Snap Bar — profondità delle miniature Fluent — 12 dicembre 2026:** le sei anteprime di layout ora hanno una gerarchia visiva più leggibile: la superficie flottante della barra riceve un'ombra morbida e un materiale leggermente più presente; ogni card ha un sottile distacco dal fondo; i singoli riquadri della disposizione includono un underlay sfalsato, una superficie arrotondata e una hairline superiore che suggerisce luce e profondità. La scheda selezionata conserva il riempimento e il bordo accent più forti, mentre le altre restano attenuate ma distinguibili. Non sono state alterate le geometrie dei preset, le proporzioni applicate al rilascio o le aree di hit testing. Modifica grafica GLES2 su `main`; build, test, CI, ISO e verifica visiva su hardware non eseguiti.


**Snap Bar — materiale neutro Light/Dark — 12 dicembre 2026:** il pannello flottante e le superfici delle sei card usano ora una texture dedicata risolta dal token semantico `ElevatedSurface`, distinta dalla texture `PrimaryAccent` riservata agli elementi d'interazione e ai bordi accentati. La separazione evita che il blu d'accento colori indiscriminatamente il materiale di fondo: la Snap Bar mantiene una base neutra coerente con il tema chiaro/scuro, mentre la selezione resta il principale segnale cromatico. La cache ricrea entrambe le texture al cambio tema. Modifica sorgente su `main`; build, test, CI, ISO e verifica visiva su hardware non eseguiti. La preferenza di sistema per la trasparenza ridotta non è ancora collegata a questa superficie.


**Snap Bar — preferenza Riduci trasparenza — 13 dicembre 2026:** il contratto condiviso `DockPresentationController` pubblica ora lo stato `reduced_transparency`; `ShellRuntime` espone `set_reduced_transparency` per ricevere la preferenza di accessibilità della sessione e inoltrarla al compositor. Il render scene cattura lo stato per ogni frame. La Snap Bar seleziona il token semantico `StrongSurface` al posto di `ElevatedSurface`, ricrea la texture quando cambia tema o policy e porta a opacità piena il pannello e le card, mantenendo bordi, ombre e gerarchia di selezione. La modalità traslucida ordinaria resta invariata. Questo completa il percorso API Shell→compositor→renderer, ma il collegamento del controllo Settings/accessibility provider alla nuova setter resta da integrare nel runtime di sistema. Modifica sorgente su `main`; build, test, CI, ISO e verifica visiva su hardware non eseguiti.


**Shell — collegamento delle preferenze di accessibilità alla Snap Bar — 13 dicembre 2026:** `ShellRuntime` può ora collegarsi al contratto canonico `AccessibilityProvider`, ricevere lo snapshot iniziale e conservare il canale di aggiornamento. Il ciclo runtime controlla il canale a ogni iterazione (timeout massimo del ciclo: 50 ms) e applica le preferenze `reduce_motion` e `reduce_transparency` tramite i setter Shell già esistenti. È disponibile `run_event_loop_with_accessibility` come entry point che collega il provider prima di avviare il normale loop con interazioni. Il vecchio entry point resta compatibile. Rimane da collegare il controller di sistema effettivamente creato dal bootstrap/Settings a questo nuovo entry point: nel repository non risulta ancora un'istanza runtime di `AccessibilityController` fuori dai test API, quindi non si dichiara che il toggle grafico Settings sia già operativo end-to-end. Nessuna build, test, CI, ISO o verifica hardware eseguiti.


**Accessibilità — composizione della sessione Shell — 13 dicembre 2026:** il composition root di `aurea-shell` crea ora un `AccessibilityController` per la sessione e un `AppearanceController` inizializzato dalla proiezione delle preferenze di accessibilità. Il runtime riceve il provider canonico attraverso `run_event_loop_with_accessibility`; ogni aggiornamento applica reduce motion e reduce transparency alle policy Shell e ripubblica lo snapshot Appearance aggiornato, preservando tema, palette e form. Il loop esegue il polling sul normale ciclo eventi. **Limiti ancora aperti:** lo snapshot iniziale usa i valori predefiniti; non sono ancora collegati persistenza delle preferenze, controlli grafici della categoria Settings → Accessibility, né un servizio IPC per le app di altri processi. Il controller resta quindi operativo nel perimetro in-process della sessione Shell, non è ancora una funzione utente end-to-end. Nessuna build, test, CI, ISO o verifica hardware eseguiti.


**Snap Assist multi-window completion flow — 13 December 2026:** after a candidate is explicitly placed, the compositor now retains the active offer, reserves the newly occupied zone, removes that surface from the remaining candidate pool, and rebuilds the choices against the still-free zones. This lets the user fill successive regions of a two-, three- or four-area Snap layout in one continuous interaction; the offer closes naturally when no actionable zone/candidate pair remains. A rejected geometry commit preserves the current offer instead of silently discarding it. Source change committed on `main`; no formatting, tests, build, CI, ISO or physical-hardware validation was performed.


**Snap group registry foundation — 13 December 2026:** the WindowManager now has a recoverable Snap-group model distinct from tabbed stacks, with workspace/output ownership, stable member surface handles and per-member destination rectangles. The registry validates unique mapped members, exposes active-workspace groups, supports explicit detachment when a window leaves Snap/Floating or moves workspace, and prunes unmapped/destroyed members while retaining minimized mapped members. **Integration still open:** the iterative Snap Assist completion path does not yet create a registry entry, and Overview/task switching do not yet present or reactivate groups. This is a model/lifecycle foundation, not a completed user-facing Snap-group feature. Source changes on `main`; no formatting, tests, build, CI, ISO or hardware validation performed.


**Snap Groups — Snap Assist completion and geometry restoration — 13 December 2026:** the Snap Assist session now retains the original snapped surface and each explicitly placed candidate with its destination rectangle. When no actionable free-zone/candidate pair remains, the compositor registers the completed arrangement as a recoverable Snap group in WindowManager; incomplete arrangements are not registered. WindowManager now validates and restores a group's complete mapped membership through the standard floating-state and XDG geometry/configure path, and the compositor exposes a restoration action that schedules output redraws. **Still outstanding:** no Overview/App Exposé or Alt+Tab UI currently lists or invokes these groups, and group restoration is not yet reachable from a user-facing control. Source integration on `main`; no formatting, tests, build, CI, ISO or physical desktop validation performed.


**Snap Group activation from Overview and App Exposé — 13 December 2026:** a primary click on a window preview now checks whether that surface belongs to a completed recoverable Snap group. If so, the compositor restores all saved member geometries through WindowManager before raising and focusing the selected application. This reuses the existing preview grid and does not expose a separate group card yet. **Remaining:** visible group badges/cards and a dedicated group-level entry point in Overview; the current activation path is member-driven. No formatting, build, tests, CI, ISO or physical-hardware validation performed.


**Snap Group visual identity in Overview/App Exposé — 13 December 2026:** the immutable render scene now captures active-workspace Snap group membership by stable Wayland surface identity. Overview/App Exposé preview artwork renders a compact theme-aware Fluent accent badge with the total group size on every preview belonging to a completed Snap group; badge textures and CPU snapshots are retained only while corresponding previews are visible. This complements the member-click restoration path delivered immediately before. A dedicated group-level card/selection remains future work; the current UI identifies group membership on each member preview. No formatting, build, tests, CI, ISO or physical-hardware validation performed.


**Snap Group interaction correction — 13 December 2026:** the earlier middle-click-to-dissolve gesture in Overview/App Exposé was nonstandard and has been removed. The supported pointer interaction remains primary-click on a member preview, which restores the whole saved arrangement and activates that member. Group dissolution is currently an internal WindowManager operation only; do not expose it through invented mouse gestures or keyboard chords.


**Snap Group keyboard management — superseded on 13 December 2026:** an earlier implementation briefly introduced `Super+Ctrl+Shift+R/G` for group restore/dissolution. These were not Windows 11 shortcuts and have been removed from the resolver and compositor. Snap-group management must use established Windows 11 interaction patterns; no custom keyboard chords are retained. Group restore remains available through the existing Overview/App Exposé selection path. No formatting, build, tests, CI, ISO or physical-hardware validation performed.


**Windows 11 Snap Groups compatibility reference — 13 December 2026:** Microsoft documents Snap Groups as group-level restore choices surfaced from taskbar app hover, Task View, and Alt+Tab. Selecting a group restores the arrangement; the same app entry can also offer an individual window. The user-facing preference is a single Snap setting controlling group visibility across these three surfaces. AureaOS follow-up work should prioritize collective group entries in Overview/App Exposé and Dock/taskbar previews, and Alt+Tab integration, rather than inventing group-specific shortcuts or gestures. Source: Microsoft Support, “Snap Your Windows” (https://support.microsoft.com/en-us/windows/experience/snap-your-windows) and Microsoft Learn, “Windows 11 overview for administrators” (https://learn.microsoft.com/en-us/windows/whats-new/windows-11-overview).


**Snap Group visual refinement — 13 December 2026:** the Overview/App Exposé membership marker is now a rounded Fluent accent badge with an overlapping-window glyph and a member count, sized and positioned consistently with its updated raster asset. It remains a membership indicator on each window preview, not a collective group card; collective group selection across Overview, Dock/taskbar hover previews and Alt+Tab remains the next functional milestone. No formatting, build, tests, CI, ISO or physical-hardware validation performed.


**Dock — contratto condiviso per Aurea Terminal — 13 dicembre 2026:** il rettangolo logico dell'icona Terminal è ora definito una sola volta nel contratto DockPresentation di aurea-desktop-api. Il renderer GLES, il click handler del compositor e l'hover delle anteprime usano lo stesso rettangolo, compreso l'ancoraggio del pannello di anteprima: si elimina così la duplicazione delle coordinate tra disegno e input. Il modello Quick Launch ora include Aurea Terminal come unico elemento preinstallato e fissato per impostazione iniziale; Store, File Manager, Browser e Mail restano disponibili come identificatori, ma non vengono aggiunti finché le rispettive applicazioni non sono distribuite. Aggiunto un test di stress deterministico con 50.000 operazioni di pin/unpin/riordino. Modifiche sorgente su main; build, test, CI, ISO e verifica visiva non eseguiti.


**Dock three-zone product contract — 13 December 2026:** the normative design and interaction specification is now documented in [docs/design/DOCK.md](docs/design/DOCK.md). The Dock has immutable left (A launcher + compact static Quick Launch) and right (fixed clock + always-visible Volume, Network and Bluetooth, with overflow only for non-essential services) zones, with a larger, independently scrollable Running Applications zone in the center. Running-app previews, badges and window grouping belong only to the center; pinned shortcuts never inherit running state. System icons open dedicated controls rather than acting as implicit toggles. The document explicitly separates approved product behavior from unfinished rendering, hit-testing, service integration and hardware validation. Source implementation is continuing; this specification does not claim the three-zone layout is already wired end-to-end.

**Dock implementation foundation — 13 December 2026:** the Shell now has a dedicated three-zone geometry model in dock/zones.rs. It reserves left and right anchors before allocating the center viewport, clamps horizontal scrolling to the center content extent, and provides center-only hit-test clipping. The SystemStatus model now separates essential audio, network and Bluetooth state from additional service/device indicators; only additional services can be split into visible and overflow groups, with duplicate service IDs removed. The design contract is documented in docs/design/DOCK.md. These are modular model/API foundations: they are not yet wired into the live Dock renderer, pointer routing, device/audio/network services or system panels. No build or tests were run; Fedora validation remains deferred.


**Dock: fixed left anchor and first live running-app entry — 13 December 2026:** the Aurea mark is now left-anchored in both shared compositor presentation geometry and the Shell layout model. Quick Launch uses a separate compact 26 px target; running applications use a 40 px target. The compositor render scene now captures the authoritative Dock window snapshot. Aurea Terminal is drawn a second time in the center only while a live Terminal toplevel exists; this running icon has its own focused/running marker, opens grouped previews on hover, and activates/restores the selected live window on click. The pinned Terminal icon remains a launch-only control and no longer triggers previews. The preview panel is anchored to the running-app position rather than Quick Launch. This first running-app path is specialized to app IDs containing “terminal”; generic app artwork and other application identities, horizontal scroll input/persistent offset, right-side service indicators and real audio/network/Bluetooth panels remain outstanding. No build, tests or hardware validation were run.


**Dock system controls — 13 December 2026:** the Quick Settings focus model now includes a dedicated Audio entry alongside Network and Bluetooth, with explicit open-for and toggle-for operations. This prepares independent volume/audio, network and Bluetooth panels without coupling a Dock click to an immediate service-state mutation. The actual service-backed controls and panel artwork/input remain integration work. No build or tests were run.


**Dock service overflow interaction model — 13 December 2026:** a focused ServiceOverflow state module now manages open/close state, keyboard focus and typed activation of entries from the non-essential overflow group. It resolves activation only against the current overflow snapshot; essential Audio, Network, Bluetooth and Clock controls cannot be activated through this path. DockManager owns this state through a dedicated accessor. The returned service identity still needs dispatch to the owning device/printer service and a rendered popover. No build or tests were run.

**Clipboard transport audit — 14 December 2026:** the current compositor path was reviewed in `Aurea-Platform/aurea-compositor/src/server/selection.rs`. Native Wayland clipboard offers are mirrored into the single session provider; receives resolve the current owner and MIME metadata before relaying bounded streams off the Wayland event loop. Client identities are mapped to provider-issued IDs and revoked on disconnect. This confirms that the standard `wl_data_device` path is the existing transport for compatible Wayland applications; a separate public Unix socket is not required for those clients. The application-facing `ApplicationClipboard` facade and Unix peer resolver are only building blocks: no production IPC listener/client has been composed, and the Terminal runtime bridge is not yet attached to an authenticated application provider during app startup. A second integration gap remains: offers written directly through `ApplicationClipboard` are not yet published as native Wayland data-device selections. The next implementation must close these two gaps without bypassing the permission broker or creating a second clipboard authority. No build, formatting, tests, CI, ISO or hardware validation was run.

**Clipboard ownership and session composition clarification — 14 December 2026:** the Shell startup in `Aurea-Shell/aurea-shell/src/app.rs` constructs exactly one `Arc<ClipboardService>`, attaches that same service to `ShellRuntime`, and moves the same shared provider into `CompositorCreateInfo.clipboard`. The compositor receives it as `Arc<dyn ClipboardProvider>`. This confirms there is one session authority shared by Shell and Compositor; do not introduce a second provider or a Terminal-owned clipboard. For ordinary native and third-party Wayland applications, `wl_data_device` remains the standard application transport. A private authenticated IPC adapter for direct `ApplicationClipboard` consumers is an additional API transport, not a prerequisite for ordinary Wayland copy/paste. The immediate remaining compositor task is to publish offers created through the application facade as Wayland data-device selections (and keep ownership, MIME negotiation, cancellation and permission revocation coherent), then validate cross-client copy/paste on Fedora. No build, formatting, tests, CI, ISO or hardware validation was run.

**Smithay server-selection API identified — 14 December 2026:** the pinned Smithay 0.7 API exposes `wayland::selection::data_device::set_data_device_selection`. It publishes a compositor-owned MIME offer to the seat's Wayland data devices and routes destination reads to `SelectionHandler::send_selection`. The current Aurea compositor implements `SelectionHandler` with `SelectionUserData = ()` and does not override `send_selection`, so this facility is not yet connected to `ClipboardProvider`. The next code change must replace the unit selection user data with a generation-safe reference to the provider offer, publish/clear it when the authoritative provider snapshot changes, and implement `send_selection` by authorizing the focused receiving client and relaying `read_for` chunks to the supplied FD on a bounded worker. It must not read payloads on the Wayland event loop, and must reject stale offer generations, unsupported MIME types, disconnected clients and revoked grants. Source: Smithay 0.7.0 `set_data_device_selection` and `SelectionHandler::send_selection` API documentation. No code change or build/test was made in this audit step.

**Clipboard selection change notification core — 14 December 2026:** the trusted provider now exposes a coalesced selection-event subscription with a monotonic revision hint. New writes, explicit clears, owner disconnects, write-permission revocations and invalid-source pruning publish wake-ups after state mutation and outside the provider lock. The event deliberately carries no offer metadata or payload: the compositor must refresh `ClipboardProvider::snapshot()` when it consumes the notification, preventing stale queued offers from becoming authority. The one-slot channel bounds pending notifications; a full channel retains its pending wake-up and the receiver refreshes the latest snapshot. The compositor has not yet subscribed to this channel, and Smithay publication/send-selection is still not wired. No build, formatting, tests, CI, ISO or hardware validation was run.


**Clipboard — compositor-owned selection bridge integrated — 14 dicembre 2026:** il compositor ora sottoscrive gli eventi coalescenti del provider condiviso e li consuma sul thread Calloop. Gli snapshot distinguono le offerte native Wayland (`owner = Some`), già gestite da Smithay, da quelle create tramite il provider applicativo (`owner = None`): queste ultime vengono pubblicate ai data device con MIME type e `ClipboardOfferId` opaco come user data; l'assenza di un'offerta cancella la selezione compositor-owned. `SelectionHandler::send_selection` rilegge l'offerta esatta tramite `read_for`, controlla il MIME e la capability del destinatario e trasferisce chunk limitati su un worker, non sul thread Wayland. Il destinatario è risolto dal focus tastiera corrente: l'API Smithay pinned documenta che `set_data_device_focus` offre la selezione al client che riceve il focus, e AureaOS aggiorna quel focus nel relativo hook. La disconnessione rimuove la mappatura ClientId e revoca la capability nel provider. Restano da verificare su Fedora le transizioni reali (focus, sostituzione, clear, revoca durante trasferimento, disconnessione) e l'interoperabilità con client Wayland indipendenti; IPC autenticato per app che usano direttamente `ApplicationClipboard` resta un'attività separata. Nessun build, test, formattazione, CI, ISO o test hardware eseguito.


**Clipboard — autorizzazione del destinatario Wayland esatto — 14 dicembre 2026:** il fork Smithay 0.7 ora inoltra il `ClientId` della richiesta `receive` anche a `SelectionHandler::send_selection`. Il compositor non deduce più il destinatario dal focus tastiera: usa l'identità effettiva del client, la mappa alla capability Clipboard di sessione e apre il flusso tramite `read_for`. La patch è circoscritta al trait e al dispatch condiviso delle offerte compositor-owned; AureaOS è fissato al commit Smithay `de538167e1b59220bb46b7c934cc7dec4148d82a`, basato sulla revisione precedente `a0dac56eee7ff361dd707c64f987fd7feb24b210`. Specifica bilingue in `docs/architecture/SMITHAY-07-SELECTION-RECIPIENT-PATCH.md`. Questo completa l'integrazione sorgente dell'identità destinatario per il ponte Wayland; non completa il trasporto IPC per le app che usano direttamente `ApplicationClipboard`. Nessun build, test, formattazione, CI, ISO o verifica hardware eseguiti: tutte le verifiche restano su Fedora.
## Shell permission-consent handoff foundation — 14 December 2026

Added a bounded, session-local ShellPermissionConsent adapter in Aurea-Shell/aurea-shell/src/permission_consent.rs. It implements the existing aurea_desktop_api::application::PermissionConsent contract and transfers sanitized requests to a Shell-owned controller through a bounded queue. Each request carries the authenticated application ID, capability, requested lifetime and validated purpose; it uses a unique in-process request ID and waits for an explicit Approved, Denied or Cancelled decision. The broker wait is bounded to 120 seconds; timeout or a dropped Shell response resolves as cancellation, never approval. Queue saturation fails closed.

ShellRuntime now owns the controller endpoint, drains requests without blocking its event loop, exposes the pending presentation data and accepts a decision only for a matching pending request ID. Shell shutdown drops pending responses so unanswered requests are cancelled rather than carried across sessions. Unit tests cover queue delivery, explicit response delivery, expired response rejection and the Shell runtime handoff.

The consent handoff foundation is now projected into a dedicated compositor panel with explicit pointer decisions and frame-revision signaling. It is still not instantiated alongside a production PermissionBrokerService, connected to an authenticated application transport, backed by durable grant storage or enforced by the Clipboard service at every operation. The consent adapter must be called from a broker worker, not the graphical event loop, because it waits for the user's response. Cargo, CI, ISO and hardware validation remain pending.

## Compositor-owned application consent surface — 14 December 2026

The Shell consent queue is now retained for the lifetime of the desktop session and paired with the compositor's shared presentation controller. The Shell publishes only the first pending request; queued requests cannot be approved before becoming the visible prompt. The compositor renders a dedicated localized consent snapshot, owns pointer hit-testing for Allow/Deny, sends typed request-ID decisions, and schedules a fresh output frame when the published presentation revision changes. Session shutdown clears the published snapshot and drops unanswered response senders, which causes the broker adapter to return Cancelled.

Focused tests cover publication revisions, stale/hidden request IDs, ordered queue advancement, and response delivery. These changes have been committed to `main`.

**Explicit remaining boundary:** the session currently creates and retains the consent adapter/queue, but `PermissionBrokerService` is not yet instantiated in the production Shell composition root. The repository still has no production durable `GrantRepository` or concrete installed-application identity resolver for the authenticated IPC path. The in-memory grant repository is development-only and must not be silently promoted to production. Therefore this completes the compositor presentation/input handoff, not end-to-end production permission enforcement. Cargo validation, CI, ISO and hardware verification remain pending.


**Clipboard — proiezione delle offerte ApplicationClipboard nel data-device Wayland — 14 dicembre 2026:** corretto `Aurea-Platform/aurea-compositor/src/compositor.rs`: il compositor non interpreta più ogni `snapshot.owner = Some(...)` come una selezione nativa Wayland. Confronta invece l'identità provider con la mappa dei client Wayland registrati. Se il proprietario è un client Wayland, Smithay mantiene la propria selezione e non viene creato un eco; se è un client autenticato della facade `ApplicationClipboard`, l'offerta viene pubblicata nel data-device Wayland usando MIME type e `ClipboardOfferId` opaco. In questo modo le app Aurea che useranno il contratto API potranno interoperare con le app Wayland tramite lo stesso Clipboard di sessione, senza provider paralleli. La modifica è solo source-level: bootstrap IPC di produzione, client IPC, broker permessi persistente, build, test, CI, ISO e verifica hardware restano da completare.


**Permission broker — repository persistente dei grant — 14 dicembre 2026:** aggiunto in `Aurea-Platform/aurea-security/src/application_grants.rs` `StorageGrantRepository`, adapter privato su Aurea Storage con archivio dedicato, record JSON versionati dal contratto API, chiavi isolate per ApplicationId, validazione strutturale, scansioni limitate, revoca conservata come record di audit e rimozione transazionale dei soli grant di sessione. L'archivio richiede durabilità e verifica d'integrità all'apertura; errori di storage o record non validi falliscono chiusi. Aggiunti anche `SystemPermissionClock` e `RandomPermissionGrantIdGenerator` come primitive fidate del broker. Il modulo è esportato da `aurea-security`. Questo non compone ancora il PermissionBrokerService nella Shell: mancano il catalogo applicazioni installate effettivamente disponibile al runtime, la policy di piattaforma, il collegamento al consenso Shell e l'avvio del listener Clipboard autenticato. Nessun cargo fmt/check/test, CI o test hardware eseguito.

## AureaOS Application Registry — architecture boundary — 14 December 2026

Added `docs/architecture/AUREAOS-APPLICATION-REGISTRY.md` to establish the distribution-independent application identity and provenance contract. AureaOS owns ApplicationId, manifest schema, capability declarations, registry records, trust policy and runtime identity; RPM and Flatpak are replaceable platform adapters only. The shared API and strict manifest/RPM-ledger parsers remain backend-neutral. The registry writer, authenticated root-owned record store, native RPM adapter, trusted Flatpak source, common runtime catalog and production broker/IPC composition are still pending. No runtime authentication or production permission enforcement is claimed by this architecture document.

## AureaOS Application Registry — persistent store foundation — 14 December 2026

Added `Aurea-Platform/aurea-security/src/linux/application_registry.rs`. The registry now has a dedicated durable Aurea Storage archive, bounded record/archive limits, stable ApplicationId-scoped keys, deterministic listing, strict manifest re-parsing, SHA-256 digest verification on every read, and exact comparison between manifest executable declarations and stored executable bindings. Internal insert/replace/remove operations are crate-private and intended only for a trusted installer transaction adapter; the public surface is read/query only. The record format carries backend provenance as metadata without leaking RPM/Flatpak identifiers into ApplicationId or permission policy.

This is persistence infrastructure, not yet an authenticated installed-application catalog. The crate-private write methods are not connected to a privileged installer, and no RPM/Flatpak provenance evidence is currently consumed by them. Filesystem ownership and descriptor-chain authentication remain the responsibility of the privileged registry backend/runtime composition. Added focused source tests for key scoping, malformed records, manifest digest mismatch and executable-binding mismatch. No cargo fmt/check/test, CI, ISO or hardware validation has been run.


**Clipboard — stato aggiornato e priorità ripristinata — 14 dicembre 2026:** ricontrollati i sorgenti su `main`: esistono già il protocollo IPC Unix, il server autenticato, il client bounded e `UnixClipboardApplication`; il precedente testo del riepilogo che parlava di client IPC assente era superato. È presente anche la proiezione delle offerte `ApplicationClipboard` nel data-device Wayland, oltre al percorso nativo `wl_data_device`. Non considerare Clipboard concluso: la priorità resta chiudere il percorso live su Fedora e dimostrare copia/incolla tra client Wayland reali; in parallelo vanno completati il bootstrap IPC con resolver install-app e PermissionBroker di produzione, l'iniezione dell'adattatore nelle app Aurea, e solo dopo UI/impostazioni e cronologia persistente. La cronologia attuale è volatile e disabilitata. Non sono stati eseguiti build, test, CI, ISO o prove hardware in questa revisione. Nessun altro sottosistema va dichiarato completato al posto di Clipboard.


**Clipboard — timeout delle sorgenti Wayland — 14 dicembre 2026:** `WaylandClipboardSource::stream` ora applica `CLIPBOARD_TRANSFER_IDLE_TIMEOUT` anche alla lettura del file descriptor ricevuto dalla sorgente Wayland. Una sorgente che dichiara un MIME ma non invia mai byte non può più lasciare occupato indefinitamente un worker del provider; durante i timeout viene anche verificato che la sorgente Wayland sia ancora viva. Il limite è applicato al flusso live e non modifica il normale copy/paste. Patch sorgente pubblicata su `main`; test Rust, build, CI e verifica hardware non ancora eseguiti.


**Clipboard IPC — condivisione delle rappresentazioni staged — 14 dicembre 2026:** `SystemClipboardIpcHandler` ora conserva le rappresentazioni ricevute in un backing immutabile condiviso tramite `Arc`. La snapshot destinata alla cronologia non duplica più i buffer (che possono arrivare a decine di MiB), ma condivide la stessa memoria; aggiunto un test unitario sul conteggio dei riferimenti. Questo riduce la pressione RAM senza cambiare il protocollo o la proprietà dei dati. Modifica pubblicata su `main`; test, formattazione, build, CI, ISO e hardware non ancora eseguiti.


**Clipboard IPC — cancellazione esplicita dei peer allo shutdown — 14 dicembre 2026:** `ClipboardIpcServer` ora conserva un handle di controllo per ogni socket autenticato attivo. Quando termina la sessione, il listener chiude entrambi i lati delle connessioni registrate prima di attendere il drain: questo interrompe anche letture idle e trasferimenti in corso, facendo scattare la normale pulizia dei transfer e delle capability nel thread peer. `ActiveConnectionGuard` rimuove la registrazione e libera lo slot anche in uscita anticipata. Aggiunti test per il rilascio del registro/capacità e per l'interruzione della lettura tramite lo stream di controllo. Patch pubblicata su `main`; test, formattazione, build, CI, ISO e hardware non ancora eseguiti.


**Clipboard IPC — cleanup garantito su ogni uscita — 14 dicembre 2026:** `ClipboardIpcServer::serve_until` ora instrada anche gli errori di `accept`, `try_clone` e avvio dei worker attraverso la stessa fase di cancellazione: interrompe tutti i socket peer già registrati e attende il drain entro il timeout. Il `Drop` del server interrompe a sua volta i peer, evitando worker detached bloccati se il server viene distrutto prima dello shutdown esplicito. La pulizia del path resta vincolata a device/inode del socket creato dal server. Patch sorgente pubblicata su `main`; nessun cargo fmt/check/test, CI, ISO o test hardware eseguito.



**Clipboard — bootstrap applicativo centralizzato nel SDK — 17 dicembre 2026:** aggiunta in `aurea-clipboard::ipc` la funzione `session_application_context()`, che risolve il socket fisso `aureaos/clipboard.sock` sotto `XDG_RUNTIME_DIR` e costruisce il normale `ApplicationContext` con il client IPC condiviso. Aurea Terminal usa questa funzione invece di conoscere direttamente il trasporto Unix o costruire il client. La Shell continua a derivare l'identità dal peer OS e ad applicare il Permission Broker: il percorso del socket non è un'identità né una concessione di permesso. Modifiche pubblicate su `main` nei commit `406a3de`, `39859b8`, `51a5367`, `0847388` e documentazione aggiornata. Limite residuo: non esiste ancora un launcher universale per tutte le future app out-of-process; Terminal è il solo eseguibile Aurea separato attualmente cablato. Nessuna compilazione o verifica è stata eseguita.
**Clipboard — primo passaggio di bootstrap applicativo — 17 dicembre 2026:** l'entry point del Terminale usa il bootstrap condiviso del SDK, che risolve il socket per-sessione nella directory runtime standard dell'utente (`XDG_RUNTIME_DIR/aureaos/clipboard.sock`). Non viene usata una variabile `AUREAOS_CLIPBOARD_SOCKET` dedicata e nessun percorso alternativo è accettato dall'applicazione. Questo è soltanto il primo adattamento del client tipizzato: non equivale ancora all'iniezione universale di `ApplicationContext` in tutte le applicazioni AureaOS, né dimostra il percorso end-to-end. Nessuna compilazione o verifica è stata eseguita; restano da integrare il bootstrap comune per ogni app Aurea, verificare la pipeline live tra app native e Wayland e completare la persistenza della cronologia.



**Sicurezza applicazioni — lettura ledger RPM ancorata a descriptor — 14 dicembre 2026:** aggiunta `read_rpm_provenance_ledger` in `aurea-security`. La funzione riceve un descriptor della directory installer già autenticata dal chiamante, apre esclusivamente `rpm-provenance.json` con `openat(O_NOFOLLOW)`, verifica directory/file root-owned, permessi, tipo regolare, link count e limite dimensionale; confronta il metadata snapshot prima/dopo la lettura includendo timestamp nanosecondi e poi applica il parser/policy esistente. Esportata dall'API Linux e documentata. Limite esplicito: il descriptor della directory deve ancora essere ottenuto con traversal no-follow da una root fissa; writer privilegiato, integrazione transazione RPM, query librpm e verifica firme restano da implementare. Patch pubblicata su `main`; compilazione e test non eseguiti.


**Sicurezza applicazioni — traversal RPM ancorato alla root — 14 dicembre 2026:** aggiunta `open_system_rpm_provenance_directory` in `aurea-security`. Apre `/var/lib/aureaos/installer` partendo da `/`, un componente per volta con `openat(O_DIRECTORY | O_NOFOLLOW)`, verificando ogni descriptor come directory root-owned e non scrivibile da gruppo/altri. Il descriptor finale si passa direttamente a `read_rpm_provenance_ledger`; nessun path fornito dal chiamante viene seguito. L'implementazione non crea la directory: provisioning e writer privilegiato restano responsabilità dell'installer. La lettura fallisce chiusa se il percorso non esiste o un componente viola la policy. Patch pubblicate su `main`; compilazione e test non eseguiti.


**Sicurezza applicazioni — caricamento ledger RPM a ingresso unico — 14 dicembre 2026:** aggiunta `load_system_rpm_provenance_ledger`, che compone traversal no-follow dalla root e lettura descriptor-relative del ledger in un'unica API. È l'ingresso raccomandato per il futuro catalogo RPM e riduce il rischio che un chiamante salti l'autenticazione della catena di directory. Non verifica ancora firme RPM né transazioni e non scrive il ledger. Patch pubblicate su `main`; la CI del commit precedente era ancora in esecuzione al momento dell'ultimo controllo.


### Linux process identity: pidfd pinning

- Implemented pidfd acquisition before procfs identity collection and liveness checks around the stable stat/status/stat snapshot.
- Added regression tests for current-process resolution, live pidfd checks and PID-zero rejection.
- Remaining: executable descriptor identity, native RPM ownership/provenance catalog and privileged installer transaction writer. This change alone does not authenticate an installed application.


### Installed application executable attribution

- Process lifetime is now pinned with pidfd throughout trusted catalog lookup, rather than only during the initial `/proc` read.
- Executable evidence now includes device/inode/mode/size from an opened `/proc/PID/exe` descriptor and is compared before/after catalog resolution.
- Remaining: native RPM ownership/provenance catalog and privileged installer transaction writer. No production RPM attribution is enabled yet.


### RPM executable file identity primitive

- Added a shared RPM device-major/device-minor/inode comparison against kernel `st_dev` and inode values, including rejection of invalid zero inodes.
- Added process resolver coverage for PIDs outside the Linux `pid_t` range.
- Still blocked on a real Fedora 45 librpm adapter that proves unique installed-package ownership and correlates verified headers with the privileged provenance ledger. The helper is not itself a catalog.


**Clipboard — regola di proprietà e flusso canonico App → Clipboard → App — 17 dicembre 2026:** formalizzata e resa vincolante la proprietà del servizio: Clipboard appartiene ad AureaOS; tutte le applicazioni, incluse quelle native, sono soltanto sorgenti o destinazioni. La Shell crea una sola istanza `ClipboardService` per sessione e condivide la stessa autorità con ShellRuntime e Compositor. La copia pubblica un'offerta MIME al servizio centrale; l'incolla richiede dal medesimo servizio una rappresentazione compatibile e riceve uno stream autorizzato e limitato. Le app non si scambiano payload direttamente, non possiedono provider privati e non usano file temporanei come canale alternativo. `wl_data_device` resta il percorso base universale per app Wayland native e Flatpak; l'IPC AureaOS è un adattatore tipizzato aggiuntivo verso lo stesso provider. La documentazione italiana/inglese di architettura, la guida sviluppatori, il contratto d'interoperabilità, il README API e il piano di verifica sono stati allineati. Aggiunti criteri end-to-end per copia/incolla testo e immagini fra app indipendenti e per Taglia dopo pubblicazione riuscita. Commit principali: `e56b861`, `fea8384`, `fb2ed59`, `df91307`, `785478e`, `7059676`, `d58f256`. Nessuna build, test, CI, ISO o verifica hardware eseguita.


**Clipboard — diagrammi di sequenza e bootstrap SDK corretto — 17 dicembre 2026:** aggiunti diagrammi Mermaid bilingui con il percorso App A → adattatore Wayland/Compositor → unico AureaOS Clipboard Service → App B, includendo autenticazione, autorizzazione, generazione dell'offerta, MIME e stream limitato. Corretto anche il bootstrap SDK: non esiste una variabile `AUREAOS_CLIPBOARD_SOCKET` iniettata dal launcher; `session_application_context()` risolve il socket fisso `$XDG_RUNTIME_DIR/aureaos/clipboard.sock` all'interno del SDK. Aggiornati i commenti del Terminale e i documenti per non descrivere un'iniezione che il codice non effettua. Commit: `0847388`, `2a5d391`, `965157d`, `9073ea8`, `670f957`, `9c5ae67`, `3ba77d3`. Nessuna build o test eseguiti.


**Clipboard — amministrazione centralizzata dei grant applicativi — 17 dicembre 2026:** il Permission Broker espone ora un'interfaccia distinta e riservata alla gestione fidata della Shell: elenco globale dei grant e revoca vincolata alla coppia ApplicationId/GrantId. Il repository Aurea Storage implementa una scansione globale limitata, valida ogni record e verifica che la chiave archivio corrisponda all'identità e all'ID contenuti nel record; l'adapter in-memory implementa lo stesso contratto per gli scenari isolati. ClipboardSecurityRuntime conserva il riferimento amministrativo separato dall'interfaccia PermissionBroker usata dalle applicazioni e lo passa esclusivamente al runtime Shell, che espone metodi di lettura e revoca per la futura UI Impostazioni. Nessun handle amministrativo viene inserito nell'ApplicationContext o nel protocollo IPC delle app. Restano da collegare il catalogo attendibile alle etichette visualizzate, la presentazione read/write per applicazione e il refresh/revoca immediata dei client Wayland attivi. Nessun test, build, cargo check, CI, ISO o verifica hardware eseguiti.


**Clipboard — snapshot per le Impostazioni e revoca circoscritta — 17 dicembre 2026:** il runtime Shell espone ora uno snapshot dedicato ai soli grant Clipboard (lettura, scrittura e permessi separati per la cronologia), con ApplicationId, GrantId, ambito e metadati temporali. La revoca Shell verifica nuovamente che il grant appartenga all'applicazione indicata e che la capability sia effettivamente una capability Clipboard prima di delegare la revoca al broker; un GrantId non Clipboard viene rifiutato. Il catalogo d'identità attuale fornisce un ApplicationId verificato ma non un nome visualizzato verificato: perciò l'interfaccia deve usare temporaneamente l'identificativo stabile, senza inventare nomi da processi o desktop file. Non sono stati eseguiti test, formattazione, build, cargo check, CI, ISO o prove hardware.


**Clipboard — revoca amministrativa vincolata alla capability — 17 dicembre 2026:** il contratto `PermissionBrokerAdministration` richiede ora alla revoca anche la capability attesa; il broker rilegge il grant per l'applicazione indicata e rifiuta la revoca se capability non corrisponde o il grant risulta già revocato. Shell passa la capability verificata dopo aver limitato la richiesta alle quattro capability Clipboard. Questo elimina la possibilità che la superficie Clipboard venga usata per revocare grant di altri domini. Rimane distinta e non ancora implementata la propagazione della revoca persistente ai client Wayland già registrati: il provider usa `ClipboardClientId` effimeri, mentre l'identità applicativa verificata non è ancora collegata a tali client nel Compositor. Non dichiarare quindi attiva la revoca immediata end-to-end. Nessun test, formatting, build, cargo check, CI, ISO o test hardware eseguito.


**Clipboard — audit autenticazione client Wayland — 17 dicembre 2026:** l'ispezione del percorso effettivo ha rilevato che `ClipboardService::register_client` assegna attualmente `Granted` a lettura e scrittura per ogni nuovo client Wayland, mentre il Compositor registra soltanto la coppia `smithay::ClientId` → `ClipboardClientId`. L'identità applicativa verificata tramite `SO_PEERCRED` è invece risolta dal listener IPC Unix e non viene ancora acquisita/riutilizzata nel percorso nativo Wayland. Di conseguenza la lista amministrativa dei grant persistenti non rappresenta ancora l'autorizzazione effettiva dei client Wayland e revocare un grant non aggiorna i permessi runtime dei client già connessi. Non applicare un default `PromptRequired` isolato: senza un'identità affidabile e un flusso di consenso per quel client bloccherebbe il clipboard nativo senza poter presentare un prompt attendibile. Prossimo intervento richiesto: introdurre un'unica risoluzione di identità kernel-authenticated per ogni connessione Wayland, associare in modo effimero l'identità verificata al `ClipboardClientId`, applicare i grant del broker prima dell'accesso e propagare revoche/aggiornamenti al provider cancellando i trasferimenti attivi. Le connessioni non attribuibili devono fallire in modo chiuso, con una UX di errore/consenso esplicita, non ricevere permessi impliciti. Nessun test, formatting, build, cargo check, CI, ISO o test hardware eseguito.


**Clipboard — acquisizione kernel del peer Wayland — 17 dicembre 2026:** `LinuxProcessIdentityResolver::capture_wayland_peer` ora costruisce il tuple `UnixPeerCredentials` a partire da PID/UID/GID ottenuti dal trasporto Wayland e da uno snapshot procfs stabile, protetto da pidfd. Verifica che UID/GID del peer corrispondano agli identificativi effettivi del processo, ricava `process_start_time` dal kernel e ricontrolla che il processo sia ancora vivo prima di restituire il risultato. Non assegna un'ApplicationId e non concede permessi: sessione logind e catalogo delle applicazioni devono ancora autenticare e attribuire il processo. La funzione è un componente preparatorio; non è ancora collegata al percorso di registrazione client del Compositor. Il caso socketpair/fork-exec resta da trattare esplicitamente: le credenziali del peer possono rappresentare il processo che ha creato la socketpair, quindi i client interni non devono essere attribuiti come applicazioni esterne. Nessun test, formatting, build, cargo check, CI, ISO o test hardware eseguito.


**Clipboard — esclusione del client interno su socketpair — 17 dicembre 2026:** `AureaCompositor::clipboard_client_id` rifiuta esplicitamente il client privato della Shell usato per l'input method. Quel client è inserito tramite `UnixStream::pair`; le credenziali peer di un socketpair non costituiscono un'identità applicativa indipendente e possono riferirsi al processo creatore. Il canale resta riservato alla funzione interna e non ottiene una capability Clipboard applicativa. Restano da autenticare i client del socket pubblico Wayland e da collegare l'identità verificata ai grant effettivi. Nessun test, formatting, build, cargo check, CI, ISO o verifica hardware eseguiti.


**Clipboard — percorso Wayland nativo semplificato — 17 dicembre 2026:** il trasferimento ordinario tra due client Wayland nativi non viene più instradato attraverso `ClipboardProvider::read_for` e il relay AureaOS. In `server/selection.rs`, `receive_selection` inoltra direttamente MIME type e FD alla `SelectionSource::send` di Smithay; `allow_selection_receive` non rende più il provider un prerequisito per il paste nativo. Smithay resta proprietario del data-device standard e della selezione per seat. AureaOS Clipboard continua a osservare le selezioni in `new_selection` per la cronologia e per l'accesso tramite API first-party; le selezioni create dall'API AureaOS continuano invece a essere pubblicate da Smithay e lette tramite il provider. Questo separa il percorso classico, già fornito dal protocollo Wayland, dai servizi aggiuntivi AureaOS e riduce un passaggio di copia/relay non necessario. Modifica sorgente pubblicata su main nel commit `37a42f0`. Non compilato né verificato a runtime; restano da verificare la cattura cronologia senza interferire con il paste, il percorso API→app Wayland, l'interoperabilità con app terze e i menu Copy/Cut/Paste.


**Clipboard — percorso nativo Wayland riportato al protocollo standard — 17 dicembre 2026:** `Aurea-Platform/aurea-compositor/src/server/selection.rs` ora inoltra il normale `receive_selection` direttamente a `SelectionSource::send` e non rende il paste nativo dipendente da `ClipboardProvider::read_for` o dai grant del provider. `allow_selection_receive` non blocca più il normale trasferimento Wayland in base a un handle AureaOS. Il provider resta utilizzato per osservare le selezioni native, gestire le funzioni AureaOS aggiuntive e pubblicare le offerte create dall'API nel data-device Smithay. I documenti di interoperabilità, guida sviluppatori, README API e architettura Clipboard sono stati allineati a questa separazione. Modifiche sorgente/documentazione pubblicate direttamente su main; nessun test, build, cargo check, formatting, CI, ISO o hardware eseguiti. La funzione non è dichiarata completata finché non sarà verificata tra due applicazioni Wayland indipendenti e nel percorso API→app Wayland.


**Clipboard — collegamento del TextEditor ai menu canonici — 17 dicembre 2026:** `TextEditor` espone ora `application_menu_bar(MenuContext)` e `context_menu_model()`. Il primo combina le capability generali fornite dall'app con lo stato effettivo del controllo testuale (selezione, undo/redo e disponibilità del testo nel Clipboard), sovrascrivendo i campi Edit per evitare che il menu mostri comandi non coerenti con il controllo focalizzato. Il secondo produce il modello contestuale standard Cut/Copy/Paste e Undo/Redo/Select All dallo stesso stato. I comandi continuano a convergere su `TextEditor::execute_async` e sulla tabella scorciatoie condivisa: il renderer deve invocare questi metodi e mantenere il focus del controllo come sorgente di verità. Commit `dc8d571`. È un'integrazione del modello UI condiviso, non prova che le app grafiche o i renderer esistenti siano già cablati; nessun test, formatting, build, cargo check, CI, ISO o verifica hardware eseguiti.


**Clipboard — dispatch delle invocazioni dei menu sul TextEditor focalizzato — 17 dicembre 2026:** aggiunto `TextEditor::dispatch_menu_invocation_async(MenuCommandInvocation)`. Il chiamante consegna l'invocazione del menu al controllo che detiene il focus; il metodo rilegge immediatamente le capability correnti prima di eseguire Cut/Copy/Paste/Select All/Delete Selection/Undo/Redo. Un comando diventato non disponibile o non gestito dal controllo restituisce `None`, così l'applicazione può evitare di applicarlo a un target obsoleto o instradarlo al proprio handler. Paste continua a produrre un'operazione asincrona cancellabile, legata all'identità e alla generazione del buffer del medesimo editor. Questo chiude il contratto di dispatch lato controllo, non implementa un renderer globale né dimostra che le app siano già cablate al focus manager. Nessun test, formatting, build, cargo check, CI, ISO o verifica hardware eseguiti.


**Clipboard/UI condivisa — coda bounded per invocazioni menu app-level — 17 dicembre 2026:** `ApplicationMenuBarController` ora può accodare un comando soltanto se compare come voce abilitata nel menu attualmente pubblicato. Il destinatario viene ricavato dall'`ApplicationId` del menu pubblicato, mai dal chiamante del dispatch; il buffer è limitato a 32 invocazioni. L'adattatore di trasporto deve prelevare tramite `take_invocation_for(authenticated_application)`, che consegna solo al peer la cui identità è stata autenticata fuori da questo controller. Ogni cambio del menu/focus azzera la coda, impedendo la consegna di comandi rimasti in sospeso al successivo proprietario. È un primitive di routing in-process, non un endpoint IPC né una conferma di consegna a un'app: restano da collegare hit-testing/attivazione nel Compositor e trasporto autenticato verso l'applicazione. Nessun test, formatting, build, cargo check, CI, ISO o verifica hardware eseguiti.


**Menu applicativi condivisi — verifica integrazione Compositor — 17 dicembre 2026:** il modello renderer-independent è già disponibile in `components/aurea-human-interfaces`: `ApplicationMenuBarPresentation`, `ApplicationMenuBarLayout`, `ApplicationDropdownLayout` e `ApplicationMenuBarState` forniscono contenuti localizzati, simboli, shortcut, geometria e stato d'interazione. Tuttavia `Aurea-Platform/aurea-compositor/src/compositor/rendering.rs::poll_application_menu_updates` legge soltanto la revisione e richiede un frame; `RenderScene` non riceve ancora la presentazione della barra. Non esiste quindi ancora hit-testing o input per i menu app-level nel Compositor. È stato aggiornato il commento del metodo per non descrivere erroneamente questa semplice osservazione della revisione come consumo del modello. Prossimo passaggio: definire un payload di scena dedicato con geometria coerente con le metriche/testo del renderer e collegare il controller d'interazione; soltanto dopo si potrà invocare il dispatcher bounded già aggiunto. Trasporto autenticato verso l'app resta separato e non implementato. Nessun test/build/check/fmt/CI/ISO/hardware eseguiti.


**Menu applicativi condivisi — presentazione nel RenderScene — 17 dicembre 2026:** `RenderScene` ora contiene un campo opzionale `ApplicationMenuBarPresentation`, inizializzato assente e impostabile tramite `with_application_menu_bar`. `AureaCompositor::render_scene` legge lo snapshot del menu pubblicato, risolve la presentazione con la locale attiva e la allega alla scena immutabile. In questo modo la presentazione semantica arriva al confine del renderer per ogni frame. Non è ancora disegnata da GLES: restano misurazione testo/metriche, layout per output, rendering degli elementi, hit-testing e stato pointer/keyboard. Il dispatcher delle invocazioni non è ancora collegato. Nessun test/build/check/fmt/CI/ISO/hardware eseguiti.


**Menu applicativi condivisi — primo rendering GLES della barra — 17 dicembre 2026:** `SmithayDrmOutput::prepare_scene_elements` include ora `prepare_application_menu_artwork`. Il presenter usa il modello localizzato già presente in `RenderScene`, rasterizza la fascia superiore e le etichette con il motore tipografico compositor esistente (Rustybuzz/Fontdue), quindi carica il risultato nel `GlesDesktopArtworkCache` locale al renderer. La texture è legata a dimensioni output, tema e contenuto dei menu; quando la barra non è presente, la relativa texture viene rilasciata dalla cache. Questo è il primo livello visivo della barra, non il completamento dei menu: layout preciso basato su misure reali, simboli, dropdown, hover/focus, hit-testing e dispatch verso l'app proprietaria restano da integrare. Nessun test, formatting, build, cargo check, CI, ISO o verifica hardware eseguiti.

**Application menu bar — first GLES composition path, 17 December 2026:** the focused application's immutable menu presentation is now converted into compositor-owned GLES artwork in the Smithay output scene. The bar background uses a 1×1 texture stretched to the output, while each localized menu label is shaped/rasterized by the existing Rustybuzz/Fontdue text path and uploaded as a separate bounded texture through the renderer-local desktop artwork cache (respecting its 256-pixel texture limit). The menu layer is placed above window chrome and panels and below the native cursor; output scaling and Light/Dark colors are applied from the frame snapshot. This is visual rendering only: dropdown layout, pointer/keyboard hit-testing, open/close state, invocation routing and app acknowledgement are still not connected. No build, formatting, tests, CI, ISO or hardware validation was run.
