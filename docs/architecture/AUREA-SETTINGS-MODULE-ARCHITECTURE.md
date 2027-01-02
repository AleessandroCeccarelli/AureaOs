<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS unified Settings module architecture

## Product rule

AureaOS has one native System Settings surface. Network, Bluetooth, Sound, Display, Power and future capabilities are categories/pages inside that surface. They are not separate applications, standalone control panels or independent service windows.

The Dock's Network, Bluetooth and Volume indicators are navigation shortcuts into the corresponding Settings page. They never directly toggle radios, open a separate mini-app or duplicate service controls.

## Layer boundaries

- **Human Interfaces:** owns localized category labels, approved Fluent/Aurea symbols, typography and visual tokens.
- **Settings Shell:** owns the window, sidebar, category selection, search, responsive navigation, page layout, keyboard focus, loading/error/unavailable presentation and module registry.
- **Settings page module:** owns one focused service domain's page model, control descriptions, user actions, validation and persistence contract.
- **System provider:** owns communication with NetworkManager, BlueZ, PipeWire/WirePlumber, logind or another platform service. It publishes typed state and accepts validated domain actions.
- **Desktop API:** carries stable technology-independent requests and snapshots between the compositor and Shell. It does not probe hardware.
- **Compositor:** renders the Settings surface and routes pointer/keyboard input using shared geometry. It does not own service state or execute platform configuration.

A page module must not open its own window, spawn its own app, create a second settings navigation tree, or access D-Bus from rendering code.

## Registration contract

`SettingsModuleRegistry` stores stable untranslated module IDs, a parent `SettingsCategory` and an explicit availability state:

- `Ready`: all controls presented by the module are backed by implemented service actions.
- `InProgress`: the page or a subset of its capabilities exists, but not every control is connected.
- `Planned`: the capability is registered for future work; no functional controls may be implied.

Modules register or update themselves by stable ID. Updating a module must preserve its sidebar position. A category may contain multiple modules; the registry is not a hardware service manager and stores no device secrets or live D-Bus objects.

The current core registry includes General, Appearance, Display & Video, Network, Bluetooth & Devices, Sound, Power, Keyboard & Touchpad, Windows & Tiling, Privacy & Security, Accessibility and About.

## Unified navigation contract

The Desktop API exposes `SettingsSection` and `DesktopInteraction::OpenSettingsSection`. A caller such as the Dock requests a semantic destination. Shell maps that stable destination to its own `SettingsCategory`, opens the existing System Settings surface and selects the requested page. The Shell retains the selected category when Settings closes.

Dock System Area hit-testing now routes Volume, Network, Bluetooth and Clock to semantic Settings destinations. Volume, Network and Bluetooth open their corresponding categories; Clock currently opens General. The fixed System Area geometry is shared by rendering and hit-testing.

## Page design

Follow the approved two-column System Settings design:

- a calm, fixed-width sidebar with search and clear selected category;
- one focused content page with a title, short explanation and grouped controls;
- native AureaOS window chrome;
- responsive back navigation on narrow windows;
- shared light/dark theme tokens, Fluent-inspired accent, soft elevation, rounded geometry and restrained blur;
- keyboard and accessibility navigation throughout.

Use macOS System Settings as a functional reference for category organization and predictable navigation, not as a source of copied artwork or palette. AureaOS remains visually consistent with its Windows 11 / Fluent-inspired desktop.

## Service rollout order

1. NetworkManager: discover and manage Wi-Fi/Ethernet connections and their security from Settings → Network; add Proxy and VPN as independent modules in the same category.
2. BlueZ: radio, discovery, capability-aware secure pairing, service authorization and connected devices from Settings → Bluetooth & Devices.
3. PipeWire/WirePlumber: input/output routing, device selection, volume and mute from Settings → Sound.
4. Display and color: outputs, resolution, refresh rate, scaling and profiles from Settings → Display & Video.
5. Power and battery, then privacy/security and additional system capabilities.

Each provider and page is a separate module. A missing provider must degrade only its own page and must never prevent Settings or the desktop from opening.

## Current implementation status

- Existing Settings category model and single System Settings panel: present.
- Existing macOS-inspired two-column product specification: present.
- Modular core Settings registry with Ready/In Progress/Planned states: added.
- Technology-independent `SettingsSection` and semantic Shell navigation request: added.
- Dock-to-section hit-testing and semantic dispatch: added using the same canonical geometry for icon rendering and pointer targets.
- Selected category now travels through the shared interaction state into each immutable render frame; the GLES scaffold renders a localized page heading and selected sidebar marker. Full sidebar labels, page layout, search, registered module readiness and service controls remain pending.
- NetworkManager provider source exists, but it is not yet a complete interactive Network page.
- Shield now has a dedicated presentation-independent page manager under `Aurea-Shell/aurea-shell/src/desktop/settings/shield_protection/`. It separates persisted preferences from effective runtime status, stages one asynchronous update at a time, and only commits the displayed preference after the Shell command reports success. A revisioned read-only preference snapshot is published by the Shell-owned supervisor after a successful durable transition and is attached to the Shell runtime independently of effective health. A Shell-owned `ShieldProtectionPageSession` now bridges those sources to the page manager, dispatches enabled/profile changes through the asynchronous Settings capability, collects completions without blocking the session loop, and refreshes effective state and durable preferences during the Shell lifecycle. The module also exposes a localized immutable `ShieldProtectionPagePresentation` and narrow Shell runtime entrypoints for reading the view and requesting enabled/profile changes. A bounded `ShieldSettingsPageController` now publishes a typed, immutable page snapshot and accepts one enabled/profile request at a time through the shared Desktop Interaction channel; requests are rejected while the service is unavailable, an update is in flight, or another request is queued; the public submission result distinguishes Accepted, Unavailable, Applying and QueueFull, and Accepted only means queued for Shell processing, not persisted or applied. The Shell publishes Applying after dispatch, then a later non-blocking session poll publishes the confirmed Idle preference state or a bounded transition error; the presentation also exposes a localized live-announcement message, plus locale-independent control roles (switch/radio), Shell-supplied localized accessible names, checked state, enabled state and busy state with applying, unavailable, failed and confirmed-success outcomes, while keeping saved preference and effective protection status separate; queue acceptance is never rendered as success. Shell attaches the controller, drains requests on its owner loop, routes them through `ShieldProtectionPageSession`, and republishes only the page manager's confirmed preference, effective state, operation and bounded error. Canonical Shield page geometry and hit testing are defined in the Desktop API. The localized presentation now includes the typed selected profile, the full effective state and a cause-specific message for each known degradation reason. It also exposes all three localized profile choices and a localized applying label, so a renderer can build a complete selector and pending-state announcement without deriving labels or translating service enums itself. The shared layout contract now also defines stable focus targets, a complete visual control enumeration, a two-stop Tab order (protection switch plus the selected profile radio), wrapping previous/next navigation within the profile radio group, typed keyboard activation for the focused switch/radio (with redundant activation of the selected profile suppressed), normalized key-press handling that ignores key-up and auto-repeat, and arrow-key profile changes that return both the new focus target and typed Shell request, hit rectangles and availability rules; the selected profile remains enabled and focusable as the checked radio option, while pointer hit testing suppresses no-op requests for the already-selected profile. Status and error panels remain informational rather than focusable controls. The Desktop API now also defines a named radio-group region for the three profile choices and live status/alert region semantics: routine status is polite, while an error is an alert. The renderer must bind the localized profile-group/status names supplied by the Shell, expose the three radio controls as one group with one Tab stop, and avoid treating the page-level busy state as a selected control state. The Shell presentation also carries a typed announcement kind and a monotonic lifecycle announcement revision. The revision advances when a request enters Applying and when its asynchronous result completes, allowing the renderer to announce each transition once even when consecutive events have identical localized wording; a locale-only re-render must not be treated as a new lifecycle event. The compositor's actual Shield page drawing and pointer/keyboard dispatch are still not connected; the controller and geometry are contracts, not a claim that the controls are already visible or interactive.
- BlueZ and PipeWire/WirePlumber providers: pending.

No build, tests, CI, ISO or physical-hardware validation is claimed for this implementation increment.


## Connectivity security scope

Network is decomposed into Wi-Fi, Ethernet, Proxy and VPN modules; Bluetooth & Devices is decomposed into inventory, discovery and pairing modules. Their security requirements, protocol choices, secret-handling rules and validation gates are defined in [AureaOS connectivity and security architecture](AUREA-CONNECTIVITY-SECURITY-ARCHITECTURE.md). All modules remain inside the single System Settings surface and use independent provider boundaries.
