<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Shell Runtime — Module Boundaries

## Purpose

The Shell runtime is a session-scoped coordinator. It connects the Shell's own lifecycle and presentation state to shared AureaOS contracts and platform capabilities. It is not a general-purpose service container and must not absorb compositor, platform-driver or application-specific responsibilities.

## Composition root

`Aurea-Shell/aurea-shell/src/runtime.rs` owns:
- the `ShellRuntime` state aggregate;
- construction and dependency injection of the session-scoped controllers;
- the internal runtime tests that exercise private state transitions.

It should not become the home for every runtime operation. New behavior belongs in the narrowest existing domain module.

## Domain modules

| Module | Responsibility | Must not own |
|---|---|---|
| `runtime/clipboard.rs` | Shell-authorized access to the single shared Clipboard provider and permission projections. | Clipboard storage/transport implementation or per-app private clipboard. |
| `runtime/text.rs` | Input-method client lifecycle, accepted text insertion, Emoji recents and bounded asynchronous replies. | Synthetic key injection or a second text/emoji catalog. |
| `runtime/presentation.rs` | Stable Shell entry points for theme/accessibility publication, Dock preference operations, Night Light and input/tiling preference forwarding. | DRM, input drivers, window placement algorithms or visual widget rendering. |\n| `runtime/dock_presentation/manager.rs` | Owns the Dock surface and preview publication channels, including motion, launcher visibility, reduced transparency and preview lifecycle. | Dock model, favorite ordering, preference persistence, window discovery or preview capture. |
| `runtime/dock/preferences/manager.rs` | Coordinates loading and saving the canonical Dock preferences through the existing strict atomic store. | Dock model mutation, presentation channels, favorite discovery or window lifecycle. |
| `runtime/dock/favorites/manager.rs` | Coordinates favorite validation/mutation, compositor snapshot publication and persistence through the Dock preferences manager. | Application catalog ownership, compositor rendering or running-window lifecycle. |
| `runtime/lifecycle.rs` | Session start/stop and event-loop orchestration. | Domain-specific power, clipboard or text policy implementations. |
| `runtime/power.rs` | Power request confirmation and the asynchronous result lifecycle. | Direct UI rendering or bypassing the authorized power backend. |
| `runtime/interaction.rs` | Compositor-originated semantic desktop interactions and Shell-owned state transitions. | Compositor internals, device access or launching filesystem actions without their owning service. |
| `runtime/preferences.rs` | Locale preference persistence and narrow desktop-state accessors. | Keyboard-layout persistence or unrelated settings stores. |

## Dependency direction

- `aurea-desktop-api` owns technology-independent contracts.
- `aurea-shell` consumes those contracts and coordinates session-level behavior.
- `aurea-compositor` remains authoritative for compositor-owned window, output and input state.
- `aurea-human-interfaces` owns shared presentation semantics and reusable controls.
- `aurea-text-services` owns its service core. Basic Clipboard is not a Shell service: the intended owner of live selection and transfer routing is the compositor's native Wayland data-device implementation; that runtime integration remains pending.

The Dock presentation, preference persistence and favorite lifecycle are now separate extracted subdomains. `DockPresentationManager` owns only the compositor-facing presentation and preview controllers. `DockPreferencesManager` coordinates the existing `DockPreferencesStore`; the strict parser and atomic file writer remain in that store. `DockFavoritesManager` coordinates favorite validation and mutations against the Shell-owned Dock model, publishes the stable five-slot snapshot through `DockFavoritesController`, and delegates persistence to `DockPreferencesManager`. The Dock model itself and running-window synchronization remain owned by `ShellRuntime` and are explicit follow-up extraction work.\n\nThe runtime submodules are not separate processes. They are source-level responsibility boundaries around a single `ShellRuntime` instance. Cross-module private coordination is limited to `pub(super)` methods. Do not widen these methods to `pub` unless they are intentionally part of the external Shell API.

## Change rules

1. Keep one domain responsibility per module and one clear responsibility per file.
2. Do not create a new crate or daemon just to shorten a file.
3. Do not move shared contracts into Shell; place them in `Aurea-APIs/aurea-desktop-api`.
4. Keep platform-specific operations behind the owning platform adapter/service.
5. Keep UI presentation out of runtime coordination.
6. Preserve public method signatures and lifecycle ordering during structural refactors.
7. Do not run builds or tests during the current refactoring pass; perform a grouped verification pass later when requested.
8. Update this map whenever ownership changes.
