<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Desktop Experience Specification

**Status:** Design specification  
**Scope:** Desktop shell, launcher, dock, workspaces, window organization, notifications and quick settings  
**Visual source of truth:** `design-system/tokens/index.css`  
**Interaction conventions:** `design-system/KEYBOARD-AND-COMMAND-CONVENTIONS.md`  
**Application rules:** `APP-DESIGN-GUIDELINES.md`

## 1. Product direction

AureaOS must feel immediately familiar to people who use a modern Windows 11 desktop. Familiarity is a usability requirement, not a lack of originality.

Windows 11 is the primary aesthetic reference. The desktop carries its recognizable visual grammar: neutral light/dark color hierarchy, familiar blue accent, subtle gradients, soft layered shadows, rounded geometry, fine borders, translucent Mica/Acrylic-like surfaces, restrained blur and saturation, Fluent-inspired controls and brief polished transitions. These define the appearance of the dock, launcher, window chrome, menus, dialogs, notifications and Quick Settings.

macOS is the primary reference for coherence and integration. The desktop, shell and applications must operate as one product: shared components, consistent interaction states, common commands, coordinated notifications, unified settings and system services that applications consume through stable APIs. A setting or capability must have one authoritative owner and update consistently wherever it appears. This is an architectural and behavioral requirement, not just a visual one.

- **Windows 11 defines the aesthetic direction:** colors, gradients, shadows, materials, rounded geometry, Fluent-inspired controls and visual effects.
- **macOS defines the coherence benchmark:** consistency across applications, shared capabilities, predictable behavior and seamless system/application integration.
- **KDE Plasma may inform selected functional decisions:** floating bottom dock, adaptable panel behavior and practical workspace organization; it does not define a separate visual style.

AureaOS must not reproduce proprietary branding, logos, artwork or exact branded assets. It translates these principles into original AureaOS identity, symbols, typography and implementation. The canonical token file defines actual values.

**First-login test:** a Windows user should be able to open the application launcher, find files, use the right-click menu, minimize/maximize/close a window, switch applications and use common shortcuts without having to learn a new desktop model.

This specification describes the intended experience. It does not claim every behavior is implemented.

## 2. Desktop composition

The default desktop contains:
- An approved AureaOS wallpaper.
- A floating bottom dock with familiar taskbar behavior.
- A launcher opened from the Aurea A mark or Super key.
- Four virtual workspaces, presented without obscuring ordinary task switching.
- Application windows with predictable title bars and standard controls.
- System notifications and quick settings.
- Familiar access to files, applications, settings and power/session actions.

The desktop must remain uncluttered. Do not introduce widgets or permanent panels merely for decoration.

## 3. Dock and taskbar behavior

The dock is AureaOS's refined interpretation of a familiar desktop taskbar.

### 3.1 Structure and ordering

The dock has three stable zones, with a deliberately ordered application area:

**Left — AureaOS entry and favorites**
- The Aurea A launcher mark is the first element.
- Immediately after the A, show exactly four user-selected favorite applications inside one visually distinct, compact shared container.
- The four favorite slots show application symbols only; do not add permanent text labels, individual square tiles or unrelated generic icon artwork.
- The A mark is visually integrated with the dock but protrudes beyond its upper and lower edges.

**Applications — running groups**
- Running applications begin immediately to the right of the four-favorite container and extend toward the right.
- Show one symbol-only button per application identity, grouping all of that application's open windows under the same button.
- Do not create a duplicate running button when an application is already represented among the four favorites.
- Preserve a stable, predictable order as applications start, close or become minimized.
- Show a restrained running/active indicator without enclosing every idle icon in a permanent square or card.
- The dock's application buttons do not display permanent application-name labels.

**Right — system status**
- Clock and date.
- Network, audio and other available device status, including battery/power where applicable.
- A notification and Quick Settings entry point.
- The status area opens the coordinated system panel described in the desktop UI specification; controls must reflect real device capabilities.

The distinction between favorites, running applications, grouped windows and minimized windows must remain understandable without adding persistent labels to every icon.

### 3.2 Appearance and placement

The dock is a floating, full-width desktop surface with rounded (never bevelled or chamfered) corners, a restrained translucent Windows-inspired neutral material, subtle border and soft layered shadow. It remains visually separated from the screen edge and wallpaper rather than becoming a permanently attached panel.

The application area follows the ordering in §3.1: Aurea A, the four favorites in one shared container, then running application icons extending left-to-right. The A mark is oversized and protrudes above and below the dock surface. Application symbols are consistently sized, clearly legible and use AureaOS's own approved transparent-symbol artwork. Do not put application symbols inside permanent square, circular, rounded-square or decorative icon tiles. The four-favorite container is the sole intentional grouping surface in this row; it must not turn each favorite into an individual tile.

The dock follows the global Light/Dark theme: light neutral material and dark text in Light mode; dark neutral material and light text in Dark mode. Use the canonical design tokens, preserve contrast over varied wallpapers and increase material opacity when necessary rather than weakening text or icon contrast.

### 3.3 Running application previews

Hovering a running-application button produces a restrained, short hover response on the icon, followed by a floating preview panel above the dock. The panel:
- Identifies the application by name and states the number of open windows.
- Shows one separate preview card for every open window belonging to that application.
- Includes the relevant window title when available.
- Keeps the pointer interaction continuous while the user moves from the dock button into the preview panel; it closes only after the pointer leaves both regions or the user dismisses it.
- Uses a brief, polished transition consistent with the global motion tokens and reduced-motion preference.

Every preview must show the latest valid, genuinely rendered visual state of its corresponding window. It must not use a generic illustration, application icon enlarged as a substitute, fabricated placeholder screenshot or a stale unrelated buffer. Preview content must be refreshed or invalidated when the source window's rendered content changes, and must remain associated with the correct window identity. The capture path must support the compositor's real rendering pipeline, including SHM and DMA-BUF-backed content with correct synchronization and lifetime handling. A partial buffer, such as the largest SHM surface selected in isolation, is not an acceptable final representation of a complete window. If a valid current preview cannot be obtained, the UI must clearly indicate that the preview is unavailable rather than inventing an image.

Hovering an individual preview may temporarily Peek that window on the desktop without changing keyboard focus or permanently altering stacking order. Selecting a preview activates that exact window, switches to its workspace when necessary, restores it if minimized, and gives it keyboard focus. The preview panel must not steal focus merely by appearing.

**Material and elevation:** the preview container uses the shared Floating Acrylic material and foreground-panel elevation. Each individual window card uses the same theme-aware surface family and canonical panel radius, but a softer semantic elevation than its parent. The card shadow, card surface, thumbnail and title strip must share one transformed geometry and motion opacity; the shadow must not lag, detach or retain a different scale during entrance, dismissal or reversal. Resolve these values through Human Interfaces semantic material, radius and elevation roles backed by the canonical CSS tokens—never renderer-local color or shadow literals. When reduced transparency is enabled, use the opaque material fallback without changing layout.

### 3.4 Visibility and full-screen behavior

Provide predictable modes:
- **Intelligent:** the dock floats during ordinary desktop use and lowers/retracts out of the way when an application occupies the screen in full-screen mode. It can be revealed again from the screen edge without changing the application's full-screen state.
- **Always visible:** the dock remains visible, including when ordinary windows are maximized; full-screen applications may still use the reserved full-screen behavior only if the user has explicitly selected that policy.
- **Auto-hide:** the dock fully leaves the visible desktop until the pointer reaches its screen-edge reveal zone or the user invokes its configured keyboard action.

The user must also be able to hide or show the dock explicitly from desktop settings or a supported system command. Intelligent lowering, auto-hide and explicit user hiding are distinct states and must not overwrite one another. A full-screen application must not accidentally trigger the dock when the user interacts with its own bottom-edge controls; use a deliberate reveal threshold and a short, predictable delay.

Do not change dock position, grouping or interaction unexpectedly. Dock animations must be brief and must not delay access.

The canonical Dock motion profile is deliberately restrained: reveal in 180 ms, retract in 150 ms, and travel no more than 12 logical pixels vertically for the ordinary reveal/retract transition. Use cubic ease-out when revealing and cubic ease-in when retracting. Reversing direction must continue from the currently sampled position without a jump. The hover response and preview-panel transition must be similarly restrained and must honor reduced-motion preferences. No bounce, elastic overshoot, streaks or decorative trails. Launcher, window-preview miniatures and Dock Quick Settings use one shared floating-panel transition: 180 ms entrance and 150 ms exit from the resolved Human Interfaces motion policy, cubic easing, a subtle 8 logical-pixel vertical settle and a 0.96→1.0 scale. Every panel floats above the Dock with its Dock-facing lower edge anchored; direction reversal continues from the currently sampled progress. Reduced motion removes translation and scaling and settles opacity immediately. No bounce, elastic overshoot, streaks or decorative trails.

## 4. Application launcher

### 4.1 Entry and dismissal

- Super / Windows key opens the launcher.
- Selecting the Aurea A mark opens it.
- Pressing Super again or Escape closes it.
- Clicking outside dismisses it when safe.
- Search receives focus immediately.
- Selecting an application launches it and closes the launcher.

The launcher should be recognizable as an application menu, not an unfamiliar full-screen control center.

### 4.2 Information architecture

Use a familiar hierarchy:
1. Search at the top.
2. Pinned/favorite applications.
3. Recommended or recent items, if enabled.
4. Full application list, with clear categories or alphabetical browsing.
5. User/session and power actions in a predictable, clearly separated area.

Search and pinned applications are primary. Recommendations must not dominate or obscure the installed application list. Users should be able to find an application without knowing its category.

### 4.3 Search

The launcher integrates with Quaero; it must not create a competing search engine.

Search may include installed applications, files and folders, settings and supported system actions. Results must be labeled, keyboard navigable, permission-aware and clear about loading, empty, unavailable or restricted states.

### 4.4 Power actions

Place three compact, labeled power controls in a horizontal row at the bottom-right of the Launcher, visually separate from application entries:

1. **Spegni** — request system power-off.
2. **Riavvia** — request system restart.
3. **Standby** — request suspend-to-RAM (system sleep), not hibernation.

Use three distinct retained Microsoft Fluent symbols for the Launcher power controls: Power for shutdown, Arrow Clockwise for restart, and Pause for Standby. Do not repurpose the Fluent Sleep symbol, whose artwork represents sleep sounds/music. The confirmation surface repeats the selected action's Fluent glyph at large scale, centered above the action-specific title and the two Annulla / Arresta-Riavvia-Sospendi buttons.

The compositor owns only drawing and pointer hit-testing. It sends a semantic power-action request to Aurea Shell; Shell invokes the systemd-logind operation through `systemctl --no-block`, without a shell command string. Never report success when the request is rejected. Keyboard access and an accessible focus/confirmation flow remain required before release.

## 5. Window behavior

### 5.1 Standard controls

Every first-party window provides recognizable minimize, maximize/restore and close controls in a consistent location and order. Their symbols, hit targets, hover states and behavior must remain consistent.

- Minimize sends the window to the dock/taskbar's running-app area.
- Maximize fills the available work area without covering reserved system surfaces.
- Restore returns to the previous window geometry.
- Close closes the window and respects unsaved work.

Do not replace standard controls with unfamiliar icons or hide them behind a custom interaction.

### 5.2 Title bar and menus

Window title bars clearly identify the application and current document or view where relevant. The application menu uses the shared menu categories and ordering defined in `APP-DESIGN-GUIDELINES.md`.

Context menus use familiar right-click behavior, standard terminology and consistent placement near the pointer, while remaining inside screen bounds.

### 5.3 Snap and tiling

**Independent user controls — normative behavior**

Snap and automatic Tiling are separate features and must have independent controls in Settings → Desktop → Window Management:

- **Snap** is a global preference for explicit placement assistance: edge/corner snapping, the Snap Layout picker, and the Snap Bar. Turning Snap off suppresses these helpers without changing automatic Tiling or existing window geometry.
- **Automatic Tiling** is a per-workspace preference. Turning it off stops automatic re-arrangement on that workspace but does not disable explicit Snap placement. Turning it on applies the selected tiling policy to eligible windows on that workspace.
- Changing either preference must not silently change the other preference, rewrite the selected layout policy, or unexpectedly move windows merely because the switch was changed. A subsequent explicit placement action may of course change geometry.
- Manual placement and Snap Layouts remain available when automatic Tiling is off, provided Snap is enabled.
- Defaults: Snap enabled; automatic Tiling disabled on all workspaces, preserving the familiar floating desktop.
- The Settings UI must show the active workspace when exposing its Automatic Tiling switch. A future “apply to all workspaces” action must be explicit, not implicit.

The shared Desktop API defines independent Snap and per-workspace Automatic Tiling preferences with revisioned snapshots. The compositor restores them from a versioned TOML file under the user's AureaOS configuration directory; System Settings exposes live controls for global Snap and Automatic Tiling on the active workspace, persisted atomically with owner-only permissions. The Super+Z picker is suppressed when Snap is disabled. Selecting one of its three cards now applies the corresponding primary zone to the active window on its current output, without enabling Automatic Tiling or moving other windows. Existing edge/split drag previews and commits are also suppressed when Snap is disabled. Maximize-hover and top-edge Snap Bar triggers, multi-window zone filling, full settings navigation, and end-to-end validation remain implementation work.


AureaOS provides a first-class tiling window manager inspired by the interaction model of COSMIC, implemented natively in the Aurea compositor. Reuse the interaction principles, not COSMIC branding or copied artwork.

**Operating modes**
- **Per-workspace automatic tiling:** each workspace independently enables or disables auto-tiling. When enabled, newly mapped eligible windows join the current layout automatically.
- **Manual tiling:** users can place a window into a directional split or snap zone without enabling automatic tiling for the whole workspace.
- **Floating:** any individual window can leave the tile tree and be moved/resized freely. Floating windows remain part of normal focus and stacking behavior.
- **Stacking / tab groups:** multiple windows can share one tile as a tabbed group. The tile displays one active application surface at a time and a compact tab strip containing every member. Tabs show the application icon and a shortened window title, expose the active member clearly, and provide keyboard and pointer selection. The active tab alone receives keyboard focus and participates in the visible scene; inactive members remain mapped and retain their state. Dragging a window onto a group's tab strip or tile body adds it to that group; dragging a tab outside the group detaches it into an independent tile or floating window according to the drop target. Closing the active tab activates the next available member; closing the final tab removes the group and collapses the layout tree. A group is a first-class tile-tree node, not merely a visual overlay or a z-order trick. Groups are scoped to one workspace and must survive workspace switches without leaking windows into another workspace.
- **Custom layouts:** users can change split orientation, resize split ratios, swap neighboring windows, and choose a layout preset. Layout state is scoped to the workspace and persisted in user settings.

**Automatic layout behavior**
- Start with a single window occupying the usable work area.
- When a second window arrives, split the current tile in a predictable balanced arrangement.
- Further windows are inserted by a deterministic binary split policy; preserve existing user-adjusted ratios whenever possible.
- Respect output work areas, panel/dock reservations, logical scaling, minimum window sizes and XDG configure handshakes.
- Fullscreen, dialogs, popups, transient windows and windows explicitly marked floating must not be forced into the tile tree.
- On window close, collapse empty branches and redistribute remaining space without unexpected jumps.
- On output hotplug or resolution/scale changes, recompute geometry from logical output bounds.
- Automatic sizing must use each output's current logical width and height, not a fixed 16:9 assumption or hard-coded pixel presets. The same layout engine must adapt independently to 4:3, 16:9, 21:9, portrait and mixed-aspect multi-monitor setups.
- In automatic mode, use a balanced 50/50 master split for standard 4:3-like outputs, 60/40 for 16:9-like outputs and 65/35 for ultrawide outputs at or above 2.1:1. These are starting proportions, not pixel sizes; all tile rectangles are calculated from the output's actual logical bounds and remain subject to minimum client sizes.
- Manual mode must preserve the user's explicit split direction and ratio regardless of monitor aspect ratio. Changing resolution, fractional scale or monitor arrangement must recalculate geometry without changing the saved manual ratio.
- Manual tile order is independent from visual stacking order: swapping tile positions must not unexpectedly raise or lower the applications in the compositor's z-order.
- Expose compositor APIs for changing workspace mode, split axis, validated master ratio and logical gap, and for swapping two mapped windows in tile order. The Shell may bind these APIs to keyboard, pointer and Settings controls; it must not emulate layout geometry itself.

**Windows 11-inspired Snap interaction**
- Snap is a window-placement interaction, not a separate desktop mode and not a global on/off switch.
- **Snap Layouts:** hovering the window's Maximize button opens the layout picker; `Super+Z` opens the same picker from the keyboard. The picker offers layouts appropriate to the current output size and the number/minimum sizes of eligible windows.
- **Drag-to-snap:** dragging a window to the top edge reveals a Snap Bar with layout zones; dragging to an edge or corner previews the corresponding half/quarter placement. Commit only on drop. Escape or cancelling the drag leaves the original placement unchanged.
- **Snap Assist:** after a placement leaves usable zones, offer eligible remaining windows to fill the open zones. Suggestions are optional and must not steal focus or move a window without an explicit selection.
- **Resize:** dragging a shared divider adjusts adjacent snapped windows together while preserving valid minimum sizes and the user's ratios.
- **Snap groups:** a completed multi-window layout is represented as a recoverable group in task switching and workspace overview. Activating a group restores its member windows and layout; it must not duplicate surfaces or create a second window manager.
- **Leaving a snap zone:** dragging a snapped window by its caption detaches it from the tile layout and returns it to a normal floating placement under the pointer. Maximize/restore and minimize remain ordinary window actions; minimizing does not destroy the group members. `Super+D` shows the desktop by temporarily minimizing/hiding visible application windows; invoking it again restores the previous visible set and placements. Closing an application removes only that member and collapses the vacated layout branch.
- **Keyboard parity:** `Super+Z` opens Snap Layouts; `Super+D` shows/restores the desktop. Existing workspace navigation and window-switching shortcuts remain distinct and must not be overloaded by Snap.
- **Touchpad parity (Windows 11 convention):** three-finger horizontal swipe switches between applications; three-finger swipe up opens Overview/Task View; three-finger swipe down shows the desktop; four-finger horizontal swipe changes virtual workspaces. Gestures are configurable and are enabled only when the device reports the required finger-count capability. Keyboard and pointer alternatives remain available for every essential action.

**General tiling interaction**
- Automatic tiling remains an optional per-workspace policy; Manual tiling and Snap Layouts are explicit placement actions and do not silently enable Automatic mode.
- Keyboard and pointer provide equivalent operations: focus directional neighbor, move/swap a tile, change split orientation, resize a split, detach a window to Floating, toggle stacking and change the active workspace's automatic-tiling policy.
- Drag-and-drop shows a live placement preview before committing the move.
- A configurable active-window hint outlines the focused tile; its color, thickness and visibility are user settings.
- Per-application rules may select tiled or floating behavior, but must never override a user's explicit one-time choice without a clear reset path.

**Settings and defaults**
- Offer Automatic, Manual and Floating workspace modes, plus per-window floating exceptions. Snap remains available independently in all workspace modes.
- Expose inner/outer gaps, default split orientation, insertion strategy, active hint, Snap Layouts and gesture preferences.
- Default to automatic tiling being **off** for existing workspaces, preserving today's familiar floating desktop. Users can enable it per workspace; first-run onboarding may offer the choice.
- Persist layout trees and user ratios safely; recover to a valid layout if a saved window no longer exists.

The compositor owns layout geometry, focus/navigation, tile membership, group restoration and configure requests. The shell owns Snap Layouts, Snap Assist, previews/overlays, gesture preferences and discoverability. A UI action must not claim a placement or mode change until the compositor confirms it. Snap Layouts and automatic tiling must share the same compositor layout engine; they must not become competing placement implementations.


### 5.3.2 Snap Bar and Snap Layouts visual treatment

The Snap Bar is a compact, centered floating surface revealed at the top edge while a window is being dragged. It is a placement aid, not a permanent desktop panel.

**Surface and hierarchy**
- Use a Windows 11-inspired neutral glass material: a softly translucent theme surface, restrained backdrop blur where the renderer supports it, a one-pixel low-contrast edge and a soft, short shadow. The bar must remain visually quiet over both bright and dark wallpapers.
- Use a 14 logical-pixel outer radius, with 10 logical-pixel inner preview-card radii. Keep the bar compact and horizontally centered, with consistent 12 logical-pixel internal spacing and generous pointer targets.
- The bar contains a short, understated heading (“Scegli una disposizione” in Italian; “Choose a layout” in English) and a row of layout previews. Avoid decorative icons, gradients, oversized labels and promotional copy.
- Each layout preview is a miniature neutral work-area outline divided into clearly visible placement zones. Use thin separators and a subtle accent tint only for the currently hovered or keyboard-focused zone. The preview must communicate proportions at a glance without imitating a live desktop screenshot.
- On hover/focus, raise the selected preview by a minimal amount and strengthen its outline; do not scale it dramatically. Selection is committed only on explicit click, key activation or drop onto a zone.
- Keep labels secondary and concise. Provide accessible names describing the layout (for example, “Due colonne”, “Tre colonne”, “Griglia quattro aree”) and expose the focused zone to assistive technology.

**Placement and behavior**
- Reveal the Snap Bar only when a dragged window enters the top-edge activation band. Anchor it to the active output's usable top edge, centered within that output rather than the full multi-monitor bounding box.
- The bar must not cover the dragged window's pointer target, steal focus, or intercept unrelated clicks. Dismiss it on Escape, drag cancellation, pointer exit from the activation band or successful placement.
- Select only layouts whose zones can satisfy the eligible windows' minimum sizes on the current output. Adapt proportions to the actual logical output bounds; never assume a fixed resolution or aspect ratio.
- Reuse the compositor's existing tile/layout engine. The Shell owns the bar's presentation and selection; the compositor validates and commits the requested placement. A rejected placement leaves all windows in their prior positions.
- Use a restrained 140–180 ms opacity/position transition, with no bounce or overshoot. Respect reduced motion and reduced transparency; when transparency is reduced, render an opaque elevated surface with the same border and hierarchy.
- Match the current light/dark theme and system text contrast. The accent is an interaction cue, not the dominant surface color.

**Responsive behavior**
- On narrow outputs, allow the layout previews to scroll horizontally or reduce the number of offered presets; never shrink targets below accessible pointer/touch sizes.
- On multiple outputs, show and commit layouts only against the output currently targeted by the drag.
- If blur is unavailable or too expensive, use the corresponding opaque neutral surface. Readability and frame pacing take priority over glass effects.

This visual contract applies to both the drag-triggered Snap Bar and the Super+Z / Maximize-hover Snap Layout picker so users encounter one consistent component. The component remains a design contract until its Shell presentation, input routing and compositor placement API are connected and validated.


**Implementation status — 7 December 2026:** `Super+Z` opens the native Snap Layouts picker in light/dark theme, and hovering the compositor-owned Maximize caption control opens the same picker when global Snap is enabled. Its three cards are clickable: selecting one places the active window in the primary zone of the chosen two-column, three-area or four-area arrangement on that window's current output. Preset geometry is isolated in the pure `tiling::snap_layout` module and covered by unit tests. Explicit Snap placement detaches only the selected window from automatic tiling without changing the workspace policy or moving other windows. This is a working single-window placement path; the other zones are not yet filled automatically and no multi-window Snap group is created. Existing compositor-owned edge/corner drag previews and commits, split previews, manual divider resizing and tab groups exist in part. The top-edge Snap Bar, Snap Assist, recoverable multi-window Snap groups, Super+D show/restore desktop, Windows-style three-/four-finger gesture mapping and a three-finger application switcher are not yet complete. Existing gesture routing currently uses three-finger horizontal swipes for workspace navigation and three-finger vertical swipes for Overview/App Exposé; migrate only with the corresponding actions and regression tests in place.

Implementation status is tracked separately from this specification. Do not mark any interaction complete until its compositor path is connected and usable on a real session.

### 5.3.1 Window appearance, depth and motion

AureaOS deliberately adds a richer visual treatment than a bare tiling compositor. Tiling geometry and window presentation are separate concerns: tiled, floating and stacked windows use the same coherent window surface style.

**Window shape and clipping**
- Use softly rounded outer window corners, with a default radius of 10 logical pixels; expose a restrained range in Appearance settings.
- Clip the complete visible window tree to the rounded outer shape, including client subsurfaces and decorations. Do not round only the title bar while leaving square buffer corners visible.
- Keep popup menus, tooltips, context menus and transient dialogs independently shaped and correctly clipped; do not accidentally clip a child popup to its parent window when the protocol places it outside the parent bounds.
- Preserve crisp text and content at fractional output scales. Radius is defined in logical pixels and converted using the active output scale.
- Provide a reduced-effects option that sets the radius to zero or a minimal value without changing window geometry.

**Elevation and shadows**
- Draw a soft, low-opacity shadow behind each top-level window, with a small vertical offset and a restrained blur-like falloff. The shadow must not alter input regions, window geometry, damage tracking or hit testing.
- Use slightly stronger elevation for the focused window and lighter, consistent elevation for inactive windows. Avoid heavy black halos and avoid stacking multiple shadows for subsurfaces.
- Keep shadows outside the clipped client content; shadow bounds must be included in damage and output clipping.
- Respect light/dark theme tokens and high-contrast/reduced-transparency preferences. Disable or simplify shadows when effects are reduced or performance is constrained.

**Tiling and focus feedback**
- Tiled windows share consistent gaps and outer margins, configurable per workspace. Default inner gap: 8 logical pixels; default outer gap: 8 logical pixels.
- The focused tile receives a thin, theme-aware accent outline or subtle title-bar emphasis. The outline must not consume layout space or shift neighboring tiles.
- A drag operation displays a live destination preview. Commit the new tile only on drop; cancellation leaves the tree unchanged.
- Stacked windows show a compact tab strip with a clear active tab and keyboard-accessible tab switching.

**Window and layout animations**
- Animate map/unmap, tile insertion/removal, tile swap, split resizing, floating/tiled transitions and workspace layout changes using one shared compositor motion policy.
- Use short eased transitions (target 160–200 ms) with no bounce, elastic overshoot or large zoom. Window content and its shadow move together; the final layout remains authoritative.
- Interruptions must start from the currently sampled geometry/opacity, not jump back to the initial state. A rapid sequence of changes must converge to the newest layout.
- Do not animate protocol-critical configure handshakes as if the client had already resized: keep the old committed buffer correctly clipped/scaled or hold the transition until the matching client commit is available.
- Honor reduced-motion immediately: switch to the final geometry without animated interpolation.

**Performance and correctness**
- Implement rounded clipping and shadows in the existing GLES scene composition path; do not create a second renderer or introduce Vulkan.
- Cache reusable shadow/shape artwork by scale, radius, theme and size class. Avoid allocating a full-resolution blur texture for every frame.
- Keep all effects damage-driven and bounded. If the compositor misses frame deadlines, reduce shadow quality before compromising input responsiveness or KMS presentation.
- Hit testing, popup placement, output membership and pointer focus continue to use the real window geometry, never the decorative shadow bounds.
- A window effect is not complete until it works for SHM and DMA-BUF clients, subsurfaces, popups, multiple outputs, fractional scaling, fullscreen and hotplug.


### 5.4 Task switching, Overview and App Exposé

Alt+Tab must provide familiar switching between open windows. The visual switcher should clearly identify applications and windows, preserve predictable ordering and support keyboard navigation. It remains a compact task switcher and must not be replaced by the larger overview.

**Desktop Overview — Super+Tab**
- Present all four workspaces together as clearly labeled workspace cards or columns.
- Each workspace preview contains scaled live or cached thumbnails of its windows, preserving their relative positions and tile/group structure.
- Selecting a workspace activates it. Selecting a window thumbnail activates that workspace and focuses the selected window.
- Dragging a window thumbnail between workspace previews moves the window to the destination workspace; dragging within a workspace may reorder or regroup it where the target is valid.
- Show empty workspaces as intentional drop targets, not as missing content.
- Keep the overview readable on small displays and multi-monitor setups; previews must be clipped to the correct output and must not expose windows from other workspaces.

**App Exposé — Super+Ctrl+Down**
- Show every mapped application window in the active workspace as a selectable card, including windows that are inactive tabs inside a tiling group.
- Cards identify the application and window title and use a representative window thumbnail where available.
- Selecting a card activates the corresponding window and, when it belongs to a tab group, activates that tab.
- Provide deterministic visual ordering and keyboard navigation; Escape dismisses the view and restores the previous focus.
- Do not confuse App Exposé with the application Launcher: it lists running windows, not installed applications.

**Tiling groups in overview**
- Group membership is visible in workspace previews: a grouped tile appears as one tile with a compact tab indicator and member count.
- Expanding or selecting the group reveals its tabs without flattening the group into unrelated tiles.
- A window may belong to only one group and one workspace at a time.
- Overview and App Exposé are views of compositor-owned window/group state. The Shell owns presentation and interaction surfaces; the compositor remains authoritative for membership, activation, focus and geometry.

## 6. File access and Fides integration

The desktop must provide familiar entry points to Desktop, Documents, Downloads, Music, Pictures and Videos. Fides is the default file manager and must preserve recognizable file-manager concepts:

- Navigation sidebar and common locations.
- Breadcrumb/location path.
- Search within the current location.
- List and grid views.
- Sorting, selection, copy, cut, paste, rename, delete and properties.
- Familiar right-click context menus.
- Clear access to mounted drives and removable media.

AureaOS may add its own folder artwork and visual finish, but must not rename common locations or hide expected file operations.

## 7. Workspaces

Four workspaces are available by default. They complement, rather than replace, ordinary window switching.

The desktop must show the active workspace clearly, provide direct selection and predictable previous/next navigation, and keep window membership understandable. Gestures are optional enhancements; every essential action must have a discoverable pointer or keyboard route.

## 8. Quick Settings

Quick Settings is a system-owned panel opened from the dock status area. It groups real controls for connectivity, audio, display, appearance, accessibility and power/session actions where supported.

Controls must reflect actual service state. Unavailable hardware capabilities must be hidden or explicitly marked unavailable. Never simulate a successful action.

The panel should be compact, recognizable and consistent with the desktop's established visual hierarchy.

## 9. Notifications

Notifications are system-managed and visually consistent across the desktop. They should be unobtrusive, readable, actionable where appropriate and grouped according to system policy.

Use macOS as a reference for refinement and consistency, not as a reason to relocate or reinvent familiar desktop workflows. Notifications must not steal focus unexpectedly, cover essential controls or imitate security prompts.

Users need predictable controls for dismissing notifications and accessing notification history where implemented.

## 10. Visual system

Dock, launcher, windows, menus, context menus, quick settings and notifications use the same semantic tokens.

The visual target combines:
- Familiar window and menu proportions.
- Soft, realistic shadows that communicate elevation.
- Restrained transparency and blur for floating surfaces.
- Clear borders and strong text contrast.
- Consistent rounded corners and icon alignment.
- Light and dark themes with equal hierarchy and legibility.
- Short, purposeful transitions.

Transparency is not mandatory when it harms readability. Reduced transparency and reduced motion settings must be respected. Do not apply glass effects indiscriminately.

## 11. Accessibility and input

All primary desktop tasks must be available by keyboard and pointer. Provide visible focus, logical focus restoration, accessible names, scalable text and status communication that does not rely only on color.

Use the shared keyboard convention document as the source of truth. Global shortcuts belong to the shell; applications must not intercept them without an explicit, documented exception.

## 12. Implementation boundaries

- **Compositor:** windows, placement, focus, input routing, workspace mechanics and presentation.
- **Shell:** dock, launcher, overview, panels and notification presentation.
- **System services:** network, audio, power, display, appearance and notification state.
- **Fides / Quaero:** file-management and search workflows.
- **Human Interfaces:** tokens, assets, component specifications, interaction rules and prototypes.

A visual control must never claim a capability that the corresponding runtime service does not provide.

## 13. First-login validation

- [ ] A Windows user recognizes the launcher and can find installed applications.
- [ ] Super opens and closes the launcher.
- [ ] Common shortcuts match the shared shortcut policy.
- [ ] Alt+Tab switches windows predictably.
- [ ] Minimize, maximize/restore and close controls are recognizable.
- [ ] Right-click opens a familiar context menu.
- [ ] Fides exposes common folders and file operations.
- [ ] The dock distinguishes pinned, running and minimized applications.
- [ ] Quick Settings shows real system state.
- [ ] Notifications are consistent and non-disruptive.
- [ ] Light theme uses a light dock surface and dark readable text.
- [ ] Dark theme uses a dark dock surface and light readable text.
- [ ] Dock labels, previews, tooltips and status indicators retain sufficient contrast over varied wallpapers.
- [ ] Light and dark themes preserve the same information hierarchy.
- [ ] Reduced motion and reduced transparency remain usable.

## 14. Final principle

AureaOS should feel familiar before users notice its originality. Preserve the mental model they already know; improve the experience through integration, consistency, polish and reliability.


## 15. Current implementation status — 4 December 2026

This specification remains the design authority; this section records source progress and must not be read as a change to the intended experience.

- **Dock artwork:** a compositor-owned GLES surface plate and oversized Aurea mark are specified for the native compositor artwork path; the former implementation was removed during compositor reconstruction. The plate spans the output and uses rounded corners; the current configured radius is 12 logical pixels.
- **Launcher artwork:** Shell owns the open/closed state and publishes it through the shared Dock presentation controller to the compositor scene. The compositor draws a large translucent panel anchored over the Aurea mark and extending right. It uses the Dock's Light/Dark material and the same 12 logical-pixel corner radius. The shadow is offset but does not enlarge the corner curvature.
- **Material ownership:** the shell's `DockPresentation` snapshot is now the sole source of Dock/Launcher surface tint, opacity, border, foreground and corner radius. The compositor consumes those values and must not select a second theme palette. Light uses neutral `#F3F3F3`, Dark uses neutral `#202020`, base opacity is 78%, the edge is theme-aware, and the shared radius is 12 logical pixels. Contrast adaptation against wallpaper remains a follow-up integration task.
- **Dock motion profile:** the shared shell-to-compositor controller now samples 180 ms reveal and 150 ms retract transitions with 12 logical pixels of vertical travel, cubic easing and reversal from the current sampled position. GLES Dock plate and Aurea mark consume the same opacity and vertical offset. Auto-hide now responds to the lower edge of each enabled output and remains revealed while the pointer is in the Dock interaction band. Fullscreen-aware Intelligent visibility and keyboard reveal are still pending.
- **Launcher content:** a static search-field surface and the headings “Preferiti” and “Tutte le applicazioni” are rendered over the approved Colosseum artwork. These labels now resolve at runtime from the active shared locale catalog; the search field remains non-interactive. The field is not interactive; there are no app entries or Quaero results. Quaero and Fides are planned applications and are intentionally not developed in this milestone.
- **Not yet implemented:** app grid/favorites, keyboard focus/roving navigation, focus restoration, complete dismissal behavior, visible Dock app/status sections, hover previews, service-backed Quick Settings, fullscreen-aware Intelligent visibility and keyboard-triggered reveal. Full Unicode shaping and CJK font fallback also remain pending.
- **Launcher motion implementation:** a shared monotonic Launcher transition controller supplies eased visibility progress; the compositor keeps the panel drawable during closing, applies opacity and subtle scale from the Aurea mark, and reverses from the sampled in-flight progress. The event loop requests output frames while the transition is active.
- **Dock motion status:** the shared Dock transition is connected to compositor frames and artwork. Auto-hide pointer-edge reveal is implemented. Fullscreen-aware Intelligent visibility and keyboard reveal remain incomplete.
- **Verification:** source commit `a5c54d68c0e82b8638fbceae7dadb4297a9f6742` passed all four jobs in CI run `47314904682`, including formatting, dependency audit and Fedora 45 build/tests. This is not ISO or hardware validation.
- **Remaining validation:** a current KIWI ISO, UEFI boot, and visible Dock/Launcher/wallpaper/pointer on the target Lenovo remain unverified.


## Physical feedback checkpoint — 10 December 2026

The specification above remains the intended product behavior, not a blanket claim of implementation. During the December 7–8 Lenovo session, the desktop was visible without reported flicker; the Launcher opened from the keyboard (A and Super), and the contextual menu appeared but its entries did not perform their actions. The user also reported incorrect single-tap touchpad behavior, a Launcher visual design that needs redesign, and a Dock that does not yet match the approved concept. Tiling was not yet exercised by dragging a real application window to the top edge.

These observations define the next interaction-completion work. Update each implementation-status bullet only when the corresponding code path is integrated; mark hardware verification separately from source implementation. In particular, do not treat a visible panel or hit-test region as proof that its menu actions work.


## AureaOS material and blur policy

AureaOS uses translucent materials deliberately, not as a global decoration.
The canonical token file is the only source for blur radius, saturation, fill,
highlight, border and fallback values. The compositor must resolve these
through Human Interfaces and pass the resulting recipe through the shared
appearance/window-style contract.

Use restrained backdrop blur where it improves separation between a floating
surface and changing content behind it:
- Launcher, Dock, Quick Settings and notification surfaces: visible glass
  treatment with a soft backdrop blur and controlled saturation.
- Snap Bar, context menus and compact transient panels: lighter, tighter blur
  so the underlying desktop remains recognizable.
- Ordinary application content: no automatic blur. Window chrome may use the
  shared Mica surface, but must not blur the application's document area.
- Dialogs: stronger material separation and elevation, without excessive
  opacity or a foggy white overlay.

Blur is an optional rendering effect, not a correctness dependency. The GLES2
baseline must provide a coherent opaque/translucent token fallback when
backdrop capture is unavailable, the user enables reduced transparency, or
the frame budget is constrained. Reduced transparency disables backdrop
sampling; it does not remove borders, focus indicators, or readable contrast.

The renderer must sample only the already-composited backdrop region needed by
the surface, use bounded downsampled intermediates and reusable blur passes,
and invalidate them only when intersecting backdrop damage or material state
changes. Never allocate a full-resolution blur target for every panel on every
frame. Prefer a small number of shared passes and reduce blur radius/quality
before affecting input dispatch, frame pacing or KMS responsiveness.

The window-style API now carries the canonical Mica blur radius and saturation
hints. This is policy propagation only: actual backdrop sampling, downsampled
GLES blur passes and damage-aware cache invalidation remain implementation work
and must not be reported as complete until rendered and physically validated.


### Shared floating-panel motion implementation

The Desktop API defines `DockFloatingPanelTransform` as the canonical normalized visual transform for Dock-attached floating panels. Launcher, grouped Dock previews and Dock Quick Settings consume the same 0.96→1.0 scale, bottom-anchored 8 logical-pixel settle, sampled opacity and shared Human Interfaces entrance/exit motion policy. Each surface remains above the Dock and retains its artwork until the closing transition completes; direction reversal starts from the sampled progress rather than jumping to an endpoint.

The compositor artwork now resolves the shared floating-panel corner radius and strong-elevation shadow from Human Interfaces tokens. Launcher, preview panels and Quick Settings use the same padded Gaussian shadow rasterizer, with theme-aware light/dark shadow colors and premultiplied alpha. Quick Settings also uses the shared Acrylic material role and remains non-modal: it does not dim the desktop.

Reduced-motion policy still governs transition timing through the shared presentation controller. The material fallback and blur path must continue to respect reduced-transparency settings and renderer capability. Automated build/CI and physical-device rendering remain verification steps; source integration alone is not proof of final visual quality.
