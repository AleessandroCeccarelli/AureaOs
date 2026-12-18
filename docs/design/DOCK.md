<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Dock — design and interaction contract

Status: approved product specification, implementation in progress.  
Last updated: 18 December 2026.

This document is the normative product contract for the AureaOS Dock. The Dock is a first-party AureaOS surface: Cinnamon and KDE inform its section model and usability, while its visual language remains AureaOS with Windows 11 / Fluent-inspired materials and motion.

## 1. Non-negotiable three-zone architecture

The Dock is one continuous visual surface divided into three independently laid-out interaction zones:

1. **Left — Launcher and Quick Launch:** fixed and immutable in position and size.
2. **Center — Running Applications:** dynamic, scrollable and allowed to use only the space between the two fixed zones.
3. **Right — System Area:** fixed and immutable in position and size, with a fixed clock and essential controls.

The center zone must never move, resize, overlap, hide, or otherwise alter either fixed side zone. Its available width is derived from the remaining space after reserving the left and right zones. If there is insufficient room, the center zone scrolls horizontally; it does not compress the fixed zones.

The left and right zones are reserved before the center is laid out. Output-size changes may recompute their output-relative positions, but the center's contents cannot influence their geometry.

## 2. Left zone: Launcher and Quick Launch

The AureaOS **A launcher mark** and the Quick Launch entries are permanent, fixed anchors on the left side.

- The A mark is always present, left-anchored, and retains its dedicated hit target.
- Quick Launch contains pinned application shortcuts, initially Aurea Terminal only.
- Quick Launch icons are intentionally smaller than running-application icons.
- A Quick Launch icon is static: no running badge, window count, preview, hover magnification, progress indicator, or running-state decoration.
- Activating a Quick Launch entry requests application launch. It does not become the running-window representation.
- The same application artwork is reused in the center when that application has running windows, but the center owns its own larger presentation instance and interactions.
- Adding or removing running applications never changes Quick Launch order, size, spacing, or position.

The launcher mark and Quick Launch are not part of the center's scroll container.

## 3. Center zone: Running Applications

The center represents the compositor's authoritative set of currently open application windows.

- Running applications use larger icons than Quick Launch.
- Applications are grouped by stable application identity (app_id); windows without a valid application identity remain separate window-scoped entries.
- Multiple windows belonging to one application produce one application entry with a grouped preview.
- A click on an application entry activates or restores its appropriate window/group.
- Hover or equivalent pointer focus may open window previews.
- Hover or equivalent pointer focus opens a grouped preview for the running application. The preview is a single horizontal strip, capped at eight cards; it must not turn into a vertical stack. The shared Desktop API computes the panel and card rectangles once for both artwork and pointer hit-testing.
- Preview cards use compositor-owned window identities and current window titles. A live thumbnail is shown when a safe SHM snapshot is available; when it is not (including DMA-BUF-only clients), retain a real selectable title card rather than inventing or reusing stale imagery.
- Moving the pointer from the running-app icon into its preview panel must keep that preview open. The hover corridor follows the same animated panel transform as the rendered panel.
- Hovering a preview card may temporarily isolate its corresponding window through Dock Peek without changing keyboard focus. A primary click activates that exact live window: restore it if minimized, switch to its workspace if necessary, raise it above other windows and give it keyboard focus; then dismiss the preview.
- Preview geometry adapts to compact outputs by uniformly scaling the panel, cards, gaps, header and insets while preserving the horizontal strip. Renderer and pointer routing must consume the same computed layout and animation sample.
- Running-state indicators, window-count badges, progress/state badges and other live decorations belong here only.
- Preview selection and window activation must revalidate window identity and liveness against compositor state before acting.
- When the last window for an application closes, its running entry disappears. Its pinned Quick Launch shortcut, if any, remains untouched.
- The center may horizontally scroll in either direction when entries exceed its visible width. Scrolling must be clipped to the center zone and must not intercept input belonging to the fixed side zones.
- Focus and keyboard navigation must remain available; scrolling is not the only way to reach an entry.

No running-state decoration is permitted on the left-side pinned shortcut.

## 4. Right zone: System Area

The fixed right zone also contains the dedicated **Quaero** entry point. Quaero is positioned to the left of the Clipboard affordance and the essential system controls, with its own 40 logical-pixel hit target and a distinct 26 logical-pixel symbol. It must remain visible whenever the Dock is visible; it is not grouped into service overflow.

Activating Quaero from the Dock opens the shared Quaero search surface centered on the active output and focuses its query field. The same surface is available through the global `Super+Space` shortcut. The Dock icon and keyboard shortcut are alternate entry points to the same Quaero state and query session, not separate search implementations.

The Launcher continues to host Quaero in its own top search field. Both entry points use the same local-first search and result contracts, but retain their own presentation placement: centered floating panel from the Dock, integrated results beneath the Launcher search field.



The System Area is a fixed-width, right-anchored region. Its geometry and placement are independent of running applications.

### 4.1 Always-visible essential controls

The following controls remain individually visible and are never hidden inside an overflow group:

- Volume / audio output
- Network
- Bluetooth
- Clock and date

The clock retains a stable dedicated position at the right edge. Essential controls retain stable order and hit targets.

The Volume, Network and Bluetooth indicators are presented together inside one shared, clickable System Controls container. Clicking anywhere in that container opens one native Dock Quick Settings panel; the individual status glyphs are informative and do not independently open Settings or mutate hardware state. The panel hosts independently registered modules for brightness, Night Shift, volume, network, Bluetooth, airplane mode and media playback. Each module owns its own service adapter, typed state and actions; the panel shell owns only module registration, ordering, layout, shared presentation and interaction routing.

The panel width remains stable while its height is content-driven: it grows or shrinks to fit the modules currently registered. Removing a module removes its space; adding one adds only its required space. If the combined content exceeds the available output height, the panel keeps its width, caps its visible viewport to the available space and enables vertical scrolling. Missing services must be shown as unavailable or the corresponding module omitted; never render a functional-looking control without a real provider. Ethernet replaces the Wi-Fi presentation while a wired link is active and reports the negotiated link speed when available. Media controls appear only while a media session is available, with artwork only when supplied by that session. The shared layout contract accepts a requested vertical scroll offset, clamps it to the content range, and returns module rectangles clipped to the visible viewport; fully hidden modules are excluded from hit testing. Duplicate module registrations and invalid dimensions are rejected.

The full System Settings surface remains the place for advanced configuration and device management. The Quick Settings panel exposes common, immediate actions without creating separate service applications or duplicating service ownership.

System Settings follows the category-navigation usability of macOS, adapted to AureaOS Human Interfaces: a persistent sidebar, search, a focused content page, keyboard accessibility, rounded surfaces, restrained shadows, and appropriate translucency/blur. The visual system remains AureaOS rather than copying macOS artwork or colors.

### 4.2 Additional services and devices

Other indicators may include USB devices, printers, removable storage, device notifications and future system services.

- When space permits, eligible additional indicators may appear individually.
- When the configured capacity is exceeded, they are grouped behind one overflow/service-group control.
- Activating that control opens a compact panel or badge-like popover listing the grouped services/devices as individually clickable entries.
- The overflow group must not absorb Volume, Network, Bluetooth, or the Clock.
- Device state must come from the corresponding system service. The Dock must not fabricate connected devices or imply unavailable data is disconnected.

## 5. Visual hierarchy and materials

The Dock uses a single coherent surface, but distinct icon scales communicate the three zones:

- Quick Launch: compact icons, approximately 26 logical px as the current initial design target.
- Running Applications: larger icons, approximately 40 logical px as the current initial design target.
- System controls: compact, consistent glyphs, approximately 18–20 logical px as an initial design target.

These values are starting design targets, not hard-coded universal pixel sizes. Rendering must account for output scale and available vertical space.

Visual language:
- Windows 11 / Fluent-inspired color, light/dark theme continuity, rounded corners and soft elevation.
- Translucency and blur only where they improve separation and legibility; never at the expense of contrast or responsiveness.
- Consistent spacing, optical alignment, hit-target sizing and restrained motion.
- Original AureaOS artwork and iconography; do not replace the project's own icon identity with an unrelated generic icon pack.
- The same application identity uses the same artwork in Quick Launch and Running Applications, with section-specific size and behavior.

## 6. Layout, overflow and interaction invariants

- Left and right zones are fixed anchors; the center receives the remaining width.
- The center clips and scrolls its own content; it never pushes fixed zones.
- System overflow groups only non-essential services.
- Essential controls remain visible and independently clickable.
- Hit-testing must use the same canonical geometry as rendering.
- Pointer, touch, keyboard and accessibility actions must respect the same section boundaries.
- Popovers and previews must be placed so they do not obscure essential controls unnecessarily and must close predictably on Escape/outside interaction.
- Dock visibility policy (Intelligent, Always Visible, Auto Hide) is separate from the three-zone layout. Hiding/revealing the Dock must not mutate section contents or preferences.

## 7. State ownership and modular API boundaries

- The compositor owns authoritative window lifecycle, focus, minimized state, output association and window identity.
- The Shell owns user-facing Dock preferences, pinned shortcuts, system-panel presentation state and localized presentation.
- System services own their respective hardware/connectivity state and publish typed snapshots to the Shell.
- The shared Desktop API carries technology-independent presentation snapshots and interaction contracts. It must not probe hardware or launch applications itself.
- Rendering consumes immutable snapshots; pointer hit-testing consumes the same canonical geometry.
- Keep focused modules for section geometry, quick launch, running-app projection/grouping, preview requests, system status, essential-control panels, service overflow, motion and rendering. Do not accumulate these concerns in one manager or monolithic file.



### Implementation update — 13 December 2026 — shared System Area status channel

A technology-independent `DockSystemStatusSnapshot` and thread-safe `DockSystemStatusController` now live in aurea-desktop-api. The compositor creation contract carries the controller through the Shell application root, Wayland server and compositor. Aurea Shell maps its typed `SystemStatus` model into the shared snapshot on the runtime loop; the compositor captures the latest immutable snapshot in each `RenderScene`. The API normalizes bounded volume and wireless signal values, clears Bluetooth activity and connected-device counts when Bluetooth is disabled, deduplicates additional service IDs, and increments a revision only when visible status changes.

This completes the Shell → Desktop API → compositor scene data path, not the service or visual path. NetworkManager, PipeWire/WirePlumber, BlueZ and device-service adapters are not connected by this change. The Dock GLES artwork does not yet draw the right-side controls from this snapshot, and pointer hit-testing/panel actions remain outstanding. No build, tests, CI, ISO or hardware verification was run.



### Implementation update — 13 December 2026 — first System Area glyph rendering

The compositor Dock artwork now reads the status snapshot captured by `RenderScene` and draws four fixed right-anchored Fluent glyphs: Volume (speaker/mute), Network (wireless or generic wired/offline), Bluetooth (ordinary or searching/pairing), and Clock. Their positions are calculated from the right-side reservation and are independent of running-app count or center scrolling. Unavailable/disconnected network and unavailable/disabled Bluetooth are visually subdued rather than presented as active. The required Regular symbols are included in the existing static theme/density preload path.

This is glyph-level rendering plus canonical hit targets for the fixed System Area controls. The compositor uses the same shared geometry for glyph placement and pointer hit-testing; Volume, Network, Bluetooth and Clock clicks now request the corresponding category in the one System Settings surface. The selected category is mirrored into the compositor frame snapshot; the current GLES scaffold shows a localized page heading and selected sidebar marker. Full sidebar labels, module readiness and service controls remain pending. The clock text/date, service controls, device overflow and full settings-page rendering remain outstanding. The default status remains unavailable until providers publish actual data. No build, tests, CI, ISO or physical visual validation was run.

## 8. Aurea Terminal: first pinned application

Aurea Terminal is the first default Quick Launch entry and is launched through the Shell's application-launch action. Once it has a live window, it also appears independently in Running Applications with the larger icon and running-app interactions. Closing the terminal window removes only the running entry; the Quick Launch pin remains.

## 9. Implementation status and explicit non-claims

The repository already contains separate Shell models for pinned entries, running-window grouping, previews, system status and Quick Settings, plus shared Dock presentation geometry and a compositor Dock artwork path.

The following are not considered complete merely because those models exist:
- left/center/right fixed-zone geometry integrated into both rendering and hit-testing;
- generic running-application artwork and icons beyond Aurea Terminal;
- running-app horizontal scroll gestures and persistent scroll position;
- live compositor-to-Shell running-window projection for every application identity;
- center-only horizontal scrolling;
- essential Volume/Network/Bluetooth panels wired to real service state and actions;
- overflow grouping and interactive service entries;
- final visual validation on Fedora hardware.

Implementation must close these integration gaps without weakening the invariants above. No feature should be described as visually or operationally complete until its rendering, input path and state source are connected.


### Implementation update — 13 December 2026

The launcher mark is now left-anchored in both the shared compositor presentation geometry and the Shell layout model. Quick Launch uses a 26 px target; running applications use a separate 40 px target. Aurea Terminal now has two distinct representations: the compact pinned icon on the left and, only while a live Terminal toplevel exists, a larger icon in the center. The center icon has a running/focus marker, opens its preview on hover, and activates/restores the selected live window on click. Hovering the pinned Quick Launch icon does not open a preview. The compositor render scene captures the authoritative Dock window snapshot for this purpose.

This is the first end-to-end running-app entry, not a generic app catalog. Rendering, preview and activation are currently specialized to app IDs containing “terminal”; generic application icon resolution, full horizontal scroll input/persistent offset, right-side service indicators and real audio/network/Bluetooth panels remain outstanding.


### Implementation update — 15 December 2026 — Quaero Dock reservation

The shared Dock presentation API now defines a dedicated Quaero glyph rectangle and a larger pointer hit target in the fixed right zone. Running-application layout reserves additional width so the center cannot scroll underneath the Quaero/Clipboard/System Area cluster. A focused API test verifies the ordering and non-overlap of Quaero, Clipboard and Volume hit targets. This establishes geometry only: the Quaero glyph rendering, click route, centered search surface, keyboard shortcut and shared live query/results pipeline remain to be integrated.


### Implementation direction — modular Dock Quick Settings

The shared Desktop API now provides a content-driven Quick Settings layout contract. The Shell can register an ordered set of typed modules with preferred logical heights; the compositor receives calculated module rectangles and panel bounds. Width is supplied by the Dock presentation policy and remains stable, while height follows registered content. Vertical scrolling is requested only when the content exceeds the output's available height. This is a layout contract, not yet a claim that the visual panel, service actions or input routing are complete.


### Implementation update — content clipping and vertical scrolling geometry

The Quick Settings layout contract now supports a clamped vertical scroll offset. It reports the full content height, the maximum valid offset and whether scrolling is needed. Returned module rectangles are clipped to the panel viewport, and fully scrolled-out modules are omitted so they cannot receive pointer input. Empty registrations, duplicate module identities, non-finite dimensions and undersized module heights are rejected. Rendering, scroll gesture routing and real service actions remain separate integration work.


### Implementation update — Dock Quick Settings panel entry point and first artwork scaffold

The Volume, Network and Bluetooth glyphs now share one canonical hit rectangle. A primary click anywhere in that container sends a dedicated ToggleDockQuickSettings interaction; the digital clock remains a separate Date & Time destination. The interaction channel tracks the new transient panel identity, and Shell runtime state publishes it to the compositor scene. The GLES panel snapshot has an initial Aurea semantic-material scaffold with independently identifiable rows for brightness, Night Shift, volume, network, Bluetooth, airplane mode and media playback. It intentionally displays no fabricated values while service-backed presentation data is not connected.

This closes the shared-container input and panel-state path plus a first visual scaffold. The panel rows are not yet service controls: brightness, Night Shift, audio, network, Bluetooth, airplane mode and media actions still need provider-backed state, individual hit targets and action dispatch. The first raster scaffold also still uses the shared panel snapshot dimensions; content-sized rendering, scroll gesture routing and clipped module hit-testing remain follow-up integration.


### Implementation update — shared Quick Settings floating-panel motion

Quick Settings now uses the same Shell-owned Dock presentation motion policy as the Launcher. The compositor samples the shared entrance/exit timing and easing, preserves the current progress when a transition is reversed, and retains the panel artwork after dismissal until the closing transition reaches zero. Its renderer applies the shared bottom-anchored scale, vertical offset and opacity transform. The render scheduler keeps requesting frames while this transition is active. The panel remains a compact Dock popover and does not dim the desktop.

Focused API tests cover entrance, dismissal, mid-transition reversal and repeated open/close stress. These changes establish transition parity; they do not claim that the Quick Settings rows are already wired to hardware services or that physical-device rendering has been verified.


### Implementation update — 17 December 2026 — Running application artwork

The compositor Dock artwork path now resolves running Wayland application IDs through the same AAIB icon catalog used by pinned Quick Launch entries. Each visible running application uses the canonical 40 px center-zone geometry and the Dock's current opacity/vertical presentation offset. The pinned entry remains a separate launch target; the running entry remains tied to live toplevel presence. Missing or invalid application artwork is still omitted rather than replaced with a fabricated icon.

This removes the renderer's previous Terminal-only artwork special case at the icon-resolution boundary. It does not yet claim universal application artwork coverage: each installed application still needs a valid AAIB asset, and running-window scroll interaction and final hardware validation remain outstanding.


### Implementation update — 17 December 2026 — Running-state feedback

Running application icons now receive a restrained indicator directly beneath the artwork, outside the icon asset itself. The currently focused application uses a wider Fluent-blue mark; other running applications use a smaller neutral mark. No permanent tile or application-name label is introduced. This is a renderer-side visual state derived from the immutable Dock window snapshot; pointer activation and preview ownership remain separate compositor responsibilities.


### Implementation update — 17 December 2026 — Running-app center scrolling

The shared Dock presentation controller now owns one persistent horizontal offset for the running-application center viewport. The compositor routes pointer-axis input to that viewport only while the Dock is visible and the pointer is inside the center well; a vertical wheel is translated to horizontal movement there. The five pinned favorites and the fixed right-side controls remain stationary, and scroll input elsewhere continues through the normal Wayland pointer path. Running icon artwork, preview anchors and click hit targets consume the same offset. The extent is calculated from the actual running-app count and the fixed center reservations (292 px left, 336 px right), and the offset is clamped to the available content.

Focused API tests cover the scroll extent, bounded offset, invalid values and reset. CI and compilation are still pending; physical wheel/touchpad behavior and multi-output validation have not yet been verified on hardware.
