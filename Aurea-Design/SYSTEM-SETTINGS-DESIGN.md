<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS System Settings — Product and Interface Specification

**Status:** Initial product direction  
**Visual source of truth:** `design-system/tokens/index.css`  
**Locale registry:** `components/aurea-human-interfaces/src/localization.rs`  
**Settings message catalogs:** `components/aurea-human-interfaces/src/localization/settings_text.rs`

## 1. Product direction

System Settings is the native, central place to understand and configure AureaOS. Its information architecture takes inspiration from the clarity, consistency and category navigation of macOS System Settings. It is not a visual clone: AureaOS owns its colors, iconography, typography, surfaces, spacing and interaction details.

The window must feel like an integral AureaOS application and follow the active AureaOS Light or Dark theme.

## 1.1 One settings application, many independent service modules

Network, Bluetooth, audio, display, power and future hardware capabilities are **sections inside this one System Settings surface**, never standalone settings applications. The Dock's shared System Controls container opens a compact, modular Quick Settings panel for common immediate actions (brightness, Night Shift, volume, network, Bluetooth and airplane mode), plus an optional media-session module. The panel and System Settings use the same service-owned providers and state contracts; Quick Settings is a focused control surface, not a second service implementation. Advanced configuration and device management remain in this System Settings surface.

Each service module owns its own provider, typed state, actions, persistence and focused page implementation. The Settings shell owns only navigation, search, shared page layout, status/error presentation and module registration. A service must not add D-Bus calls or hardware logic to the Settings renderer. The compositor must never own service configuration.

A category can host multiple registered modules over time. Modules register stable untranslated identifiers and a parent category; the sidebar order is stable, and the page reports Ready, In Progress or Planned. A missing service must be represented honestly. The registry must not make an unavailable switch look functional.

The initial service boundaries are:

- **Network:** NetworkManager adapter, known networks, connection lifecycle and network-specific security.
- **Bluetooth & Devices:** BlueZ adapter, adapter state, discovery, pairing and connected peripherals, including battery percentage when the peer reports it.
- **Keyboard:** keyboard layout, input language, repeat behavior and shortcuts.
- **Pointing:** mouse, touchpad and graphics tablets (including Wacom devices).
- **Sound:** PipeWire/WirePlumber adapter, input/output devices, routing, volume and mute.
- **Display & Video:** output inventory, resolution, refresh rate, scaling, color profiles and Night Light.
- **Power:** systemd-logind/power policy, battery and power behavior.
- **General / Date & Time:** locale, date/time presentation and system-wide preferences.
- **Privacy & Security:** permission and protection controls, each backed by its owning service.

Do not implement every category in one pass. Each module is independently testable and can be added without changing the navigation shell or unrelated providers.

## 2. Window composition

Use a familiar two-column settings layout:

- **Navigation sidebar:** fixed-width category list, search field near the top, clear selected state and optional grouped headings when the category count grows.
- **Content area:** title for the selected category, concise explanation where useful, then well-separated groups of related controls.
- **Window chrome:** standard AureaOS title bar and window controls. Do not invent a separate settings-only window frame.
- **Responsive behavior:** on narrow windows, collapse the sidebar into a category navigation view with a clear back action. Never squeeze labels or controls until they become unreadable.

The navigation sidebar should remain visually quiet. The selected category uses the shared Windows-inspired blue interactive accent and a legible neutral selected-state surface. Do not copy macOS selection colors, Windows icons or either platform's exact artwork.

## 3. Initial categories

Keep the initial category names stable and localizable:

1. General
2. Appearance
3. Display & Video
4. Network
5. Bluetooth & Devices
6. Sound
7. Power
8. Keyboard & Touchpad
9. Privacy & Security
10. Accessibility
11. About

Categories may be grouped visually later, but their meaning and identifiers must not depend on translated labels.

## 4. AureaOS visual language

Use semantic tokens from `design-system/tokens/index.css`:

- Window and content surfaces: `--aurea-surface-window`, `--aurea-surface-elevated`.
- Floating or grouped surfaces: `--aurea-surface-panel`, `--aurea-panel-bg`.
- Text: `--aurea-text-primary`, `--aurea-text-secondary`, `--aurea-text-muted`.
- Selection, links and focus: `--aurea-accent-primary`, `--aurea-accent-strong`, `--aurea-focus` (the shared Windows 11 continuity accent).
- Borders and depth: `--aurea-border-subtle`, `--aurea-border-strong`, `--aurea-shadow-soft`.
- Geometry: `--aurea-window-radius`, `--aurea-panel-radius`, `--aurea-control-radius`, and the shared spacing scale.
- Typography: `--aurea-font-ui` and the approved AureaOS font resources.

Light and Dark use the neutral Windows 11 color direction and shared Fluent-inspired blue accent, while preserving the same layout, information hierarchy, contrast and control states. Do not hardcode a separate palette inside Settings. Use neutral layered surfaces; transparency and blur are restrained and never compromise readability. Respect reduced-transparency and reduced-motion preferences.

## 5. Interaction principles

- Search filters settings by localized title, description and supported keywords.
- Sidebar navigation is fully keyboard accessible and retains the selected category.
- Controls show their actual service-backed state, including loading, unavailable and error states.
- Changes that cannot be applied immediately must clearly explain whether they require confirmation, logout or restart.
- Destructive or security-sensitive actions require clear explanation and appropriate confirmation.
- Do not display a switch or slider as functional until its owning system service can read and apply the value.
- All controls expose accessible names, roles, visible focus and scalable text.

## 6. Localization requirements

Initial locale set: Italian; English (United States and United Kingdom); German; French; Spanish; and Portuguese (`pt`, displayed as “Português”); the initial wording follows European Portuguese. Italian is the first listed locale and the AureaOS default when no host locale is available.

- Every user-visible string uses a stable message identifier; translated text is never used as a program identifier.
- Locale identity and persisted preferences use canonical BCP 47 tags. Italian is the product's default language when no host locale is available; an explicitly unknown or deferred host language falls back to US English. English (United States) and English (United Kingdom) remain distinct regional choices.
- The initial locale registry exposes seven choices across seven supported locale entries: Italian, US English, UK English, German, French, Spanish and generic Portuguese (`pt`). The Portuguese catalog currently follows European Portuguese wording; `pt-PT` normalizes to `pt`, while `pt-BR` remains deferred until a Brazilian Portuguese catalog exists. UK English currently uses the US English catalog until regional wording is added. Dutch, Polish, Russian, Japanese and Simplified Chinese remain deferred; dormant catalog entries are retained for future work, but the public resolver forces these locale variants to the US English fallback until they are explicitly enabled.
- Interface language is independent from keyboard layout; changing one must never silently change the other.
- Right-to-left languages, including Arabic, are deferred until AureaOS has complete bidirectional text and mirrored-layout support. They are not included in the initial locale registry.
- The compositor loads one shared immutable outline-font set containing Noto Sans UI, Noto Sans Symbols 2 and Noto Sans Math. Font bytes are retained for shaping, while fontdue rasterizes the glyph IDs produced by Rustybuzz. Fallback selection is performed per Unicode grapheme cluster, so a base character and its combining marks stay together on one face; contiguous clusters using the same face are shaped as a run, applying OpenType substitutions, kerning, advances and glyph positioning before rasterization. The renderer resolves paragraph embedding levels and visual run order with the Unicode Bidirectional Algorithm, then shapes each directional run with Rustybuzz. RTL fallback-face runs are traversed in visual order. Noto Color Emoji is packaged and registered with Fontconfig, but the compositor's current fontdue path does not render its color bitmap glyph tables: emoji in compositor-owned text are therefore not yet supported as full-color artwork. Emoji support must use a dedicated color-glyph rasterization path (including multi-codepoint ZWJ sequences, variation selectors, skin-tone modifiers and regional-indicator flags), preserve grapheme-cluster boundaries, and composite premultiplied RGBA without converting the artwork into monochrome outlines. Keep this separate from ordinary outline-font shaping. Full line breaking, complete mixed-script fallback and CJK font coverage also remain unimplemented. The current Unicode Bidirectional Algorithm integration does not implement UAX #9 L3 combining-mark reordering or L4 mirrored glyph substitution, and the pinned Rustybuzz 0.14.1 is based on HarfBuzz 4.3.0. RTL locales must remain disabled until these gaps, font coverage, layout mirroring and visual tests are completed.
- Locale tags normalize POSIX encoding suffixes, modifiers and underscore separators, so values such as `it_IT.UTF-8`, `it_IT@euro` and `en-GB` resolve correctly. Unsupported or deferred locales always resolve to US English, even if a dormant translation catalog exists.
- Language changes update all first-party shell and application surfaces consistently.
- Dates, times, numbers, units and sorting follow the active locale rather than manually concatenated strings.
- Missing translations fall back to English and are detectable during development.
- Do not mix Italian and English in the same interface except for proper names and technical identifiers.

## 6.1 Dock preferences module

Dock preferences belong inside the existing **System Settings → Window Management → Dock** page. They are not a separate settings application and do not belong in the compositor's configuration surface.

The page owns the following user preferences:

- **Displays:** show the Dock only on the primary display (default), or on all connected displays. In all-displays mode, each output receives its own full-width Dock presentation; never create one surface spanning the combined virtual desktop.
- **Visibility:** Intelligent, Auto-hide, or Always visible. Intelligent hides the Dock while a fullscreen window is active; Auto-hide reveals it from the screen edge, pointer hover or keyboard reveal; Always visible keeps it present.
- **Favorites:** manage up to five installed applications, reorder by drag and drop, remove favorites, and add applications from the installed application catalog. The running-app area remains separate and never pins applications automatically.
- **Window previews:** enable or disable grouped previews for multiple windows belonging to the same running application.

Display scope is a global preference, while output geometry, scaling and running-window projections are resolved independently for each output. Favorite ordering is shared across outputs. Running applications and previews are scoped to the output where their windows are presented.

The Settings page must reflect the effective Shell state and persist user changes. Do not expose a control as ready until its setting can be loaded, changed, applied to the Dock runtime and restored in a later session. Until those connections exist, the registry reports the Dock module as In Progress.

## 6.2 Current source foundation

The Shell already has a stable category navigation model and the single System Settings panel. A modular registry now describes the initial pages and their readiness without moving service logic into the UI. The Desktop API exposes semantic section navigation, and the Dock's fixed Volume, Network, Bluetooth and Clock hit targets now use canonical geometry shared by drawing and pointer input. Activating those targets requests the corresponding category in the one Settings surface.

The visual Settings surface is not yet complete: the compositor now consumes the selected category and renders a localized page heading plus selected sidebar marker, but the sidebar labels, complete page layout, search, registry readiness and service-specific controls remain outstanding. Do not treat the navigation scaffold as a finished Settings UI.

## 7. Implementation order

1. Shared locale registry, canonical language tags and fallback behavior. (Implemented.)
2. Persisted language preference and host-locale detection for all supported locales. (Implemented.)
3. Initial Settings message catalogs for the selected languages. (Implemented; UK English uses the US English catalog for now.)
4. Runtime locale propagation to Launcher power controls, Launcher headings/search placeholder, Overview, App Exposé, Snap Layouts, desktop context menu, workspace label, initial Settings scaffold and Power Confirmation artwork. (Implemented at source level.)
5. Shared font loading, fallback selection and OpenType shaping for left-to-right runs. (Implemented at source level; compilation and visual verification pending.)
6. Complete bidirectional paragraph layout, mixed-script fallback and broader script coverage.
7. Native Settings window, sidebar, category navigation and search.
8. Connect existing appearance, pointer, touchpad, display and Night Light controls.
9. Add service-backed Network, Bluetooth, Sound and Power sections as their services become available.
10. Add accessibility, privacy/security and About details.

A section may be visible before every feature is implemented, but unavailable controls must be clearly marked and must not pretend to work.

## 8. Acceptance criteria

- [ ] Settings follows the AureaOS theme tokens in Light and Dark.
- [ ] The navigation and content hierarchy is familiar and easy to scan.
- [x] Initial Settings message catalogs cover all current Settings identifiers for Italian, US English, German, French, Spanish and Portuguese (`pt`). UK English currently falls back to the US English catalog.
- [x] Current Launcher, Overview, App Exposé, Snap Layouts, desktop context menu, workspace label and Power Confirmation labels resolve through the active locale catalog.
- [ ] Every future Settings label and every first-party application surface is connected to the shared locale at runtime.
- [ ] The Settings language picker enumerates `Locale::SUPPORTED` and displays each `Locale::native_name()`.
- [ ] Selecting a language updates the active shell locale and persists the canonical tag without changing keyboard layout.
- [ ] Future RTL locales mirror layout and text direction across every first-party surface before being enabled.
- [ ] Switching language updates labels without changing the selected category.
- [ ] Search and category navigation work with keyboard and pointer.
- [ ] Existing settings APIs are connected to real controls.
- [ ] Unsupported services are represented honestly.
- [ ] Reduced motion, reduced transparency, focus and text scaling are respected.


## Locale preference integration contract

The macOS-inspired System Settings visual surface is a separate future UI task. Locale selection must use the existing Shell service rather than introducing persistence inside the renderer:

- Enumerate `Locale::SUPPORTED` and show `Locale::native_name()` as the primary label.
- Resolve the flag artwork key with `Locale::flag_asset_name()`; load the offline premultiplied RGBA asset from `/usr/share/aureaos/human-interfaces/flags/{code}-48.rgba`.
- Treat flags as supplementary visual cues. Never use a flag instead of the language name, and keep US and UK English as separate choices.
- Submit `DesktopInteractionSender::set_locale(locale.language_tag())`. The Shell validates the canonical tag, updates `SystemSettings` immediately, and persists it in `~/.config/aureaos/locale.conf`. Read `DesktopInteractionSender::locale_preference_status()` to distinguish Pending, Saved and Failed; only show a confirmed selection after Saved.
- Locale selection must not modify the independent keyboard-layout preference.
- The panel must surface a persistence error rather than showing a selection as saved when the Shell rejected the request.


### Privacy & Security interaction model — macOS reference

The Privacy & Security experience follows the information architecture and interaction pattern demonstrated by the supplied macOS screenshots. This is the functional and navigational reference; all artwork, typography, colors, surfaces, spacing and effects remain native AureaOS.

The experience has three levels inside the same System Settings window. **macOS is the reference for functions, information architecture and interaction behavior; AureaOS is the exclusive visual identity.** Do not imitate iOS or macOS artwork, window chrome, typography or palette.

1. **Privacy & Security overview.** Show an introductory card, followed by grouped category rows. Each row has a Human Interfaces symbol, localized title, concise access summary/count and a disclosure affordance. Examples include Location Services, App Tracking / data sharing, Calendars, Contacts, Files & Folders, Camera, Microphone, Screen & System Audio, Bluetooth Services, Clipboard, Notifications and AI & Context. The overview summarizes actual provider data; it must not fabricate counts.
2. **Resource page.** Selecting a category opens its own page. Sensitive resources such as Location, Camera and Microphone begin with a master system switch, followed by explanatory text and resource-specific options. A master switch disables that resource system-wide; it does not erase individual app decisions.
3. **Per-application access list.** Below the resource controls, list only installed applications that have declared or requested that capability. Each row uses the app's Human Interfaces icon and display name, with an individual switch or disclosure row according to the permission model. The switch reflects the effective grant and changes it through the central broker; it is never a decorative local UI state. Show usage context such as "While using" or "In use" only when the provider can reliably report it. An application that has never requested access may be omitted or shown in a separate clearly labelled section, but must not be presented as already authorized.


For **Location Services**, the page must provide:
- A system-wide Location Services switch.
- A separate Location Alerts / location-related notifications destination when a provider exists.
- A concise explanation of the location sources used by AureaOS, but only those actually implemented and available (for example GNSS/GPS, Wi-Fi positioning or Bluetooth positioning must not be claimed without a working provider).
- A separate location-sharing destination only when an actual sharing service exists.
- The per-app list with each app's effective authorization, access scope and usage indicator where available.

For **Camera** and **Microphone**, use the same structure: a master resource switch and per-app toggles. Do not copy Location-only options into unrelated resource pages. An app may have access to one resource and be denied another; permissions are independent.

For **Files & Folders**, **Contacts**, **Calendars**, **Clipboard** and other scoped resources, use disclosure rows when the permission needs a more detailed scope selector rather than forcing every resource into a binary switch. For example, file access should show the selected folders or portal grants; clipboard read, write and history are distinct capabilities.

The central overview's counts and summaries must be computed from the policy/provider snapshots: for example, number of apps with access, apps allowed only while in use, or apps currently using a resource. Do not display fabricated activity history or access counts. If usage telemetry is not yet available, omit the indicator instead of guessing.

All changes go through the shared access-control broker and the owning provider. Master switches, per-app decisions, temporary grants, usage indicators and revocation must be reflected in the next authoritative snapshot. Revoking a grant must also stop an active capture/session when relevant. Provider absence, unknown app identity or storage failure must fail closed for sensitive capabilities.

### Privacy & Security visual language

Use the supplied screenshots as the hierarchy reference: calm page background, a clear centered page title, large grouped rounded cards, generous vertical spacing, subtle separators, concise secondary text and recognizable category/app symbols. Recreate this with AureaOS semantic tokens, Human Interfaces assets and typography—not iOS status bars, iOS navigation chrome, copied app artwork or hard-coded iOS green switches. Use AureaOS accent and semantic state colors consistently in Light and Dark themes. Keep the content scrollable and preserve comfortable touch targets as well as pointer and keyboard access.

### Bluetooth & Devices interaction model

The Bluetooth category uses a macOS-inspired sequence inside the AureaOS Settings shell: a master Bluetooth power control; a distinct visibility control (Visible / Hidden); an explicit nearby-device search action; then separate Known and paired devices and Nearby devices sections. Power, discoverability and scanning remain independent controls. Paired device rows expose connection, trust and Forget actions without conflating those states.

Requests to access an individual Bluetooth service/profile are mediated by BlueZ Agent1 and shown as an explicit service authorization prompt with the requested UUID and Allow / Reject choices. Device pairing or trust is never a blanket grant for every service. Persistent per-service permission switches require a later service inventory and policy store; they must not be simulated using BlueZ's device-wide Trusted property.


## 7.1 Pointing device inventory and page readiness

The native Pointing page consumes the compositor's existing
`PointingDeviceService` inventory. Its render snapshot contains connected
device descriptors and discovered capabilities only; it must not infer
features from a product name or vendor ID. Inventory changes invalidate the
Settings artwork so newly connected and removed devices are reflected without
restarting the desktop.

The inventory view is a foundation, not a declaration that all settings are
implemented. Mouse, Touchpad, Touchscreen and Pen need distinct device-focused
pages or subpages with per-device selection. Each control must be connected to
its owning settings API, report unavailable capabilities honestly, and persist
only through the corresponding service. The Pen page must expose the existing
pressure-curve and tip/barrel/eraser action settings through the live
`PenSettingsController` before it is considered ready.
