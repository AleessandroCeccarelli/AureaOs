<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Notification Service

**Status:** notification manager, Shell session-bus transport and Shell-side presentation controllers are implemented in source; native Wayland surface presentation is not yet integrated
**Reviewed:** 2 January 2027
**Crate:** `Aurea-APIs/aurea-notifications`  
**Italian counterpart:** [Servizio notifiche AureaOS](../it/ARCHITETTURA-SERVIZIO-NOTIFICHE.md)

## Decision

System notifications are one shared service. Every application, first-party or third-party, publishes through the `NotificationProvider` contract in `aurea-desktop-api`; no application draws notification surfaces, keeps its own notification history or implements its own Do Not Disturb. This follows the platform rule that notifications, appearance, accessibility and permissions are shared platform experiences.

## Responsibilities

The contracts (request, urgency, category, lifetime, actions, delivery policy, lifecycle events, `NotificationProvider`, `NotificationCenterProvider`) live in `aurea-desktop-api`. The crate `aurea-notifications` is the trusted implementation behind them. One file, one responsibility, one manager:

| File | Responsibility |
|---|---|
| `manager.rs` | `NotificationManager`: the only place that combines identity, policy, rate limit, history, expiry, events and presentation |
| `scoped.rs` | `ScopedNotifier`: a provider bound to one producer identity; an application can publish and dismiss only as itself |
| `source.rs` | `NotificationSource`: producer id and category assigned by the trusted layer; the system identity cannot be claimed by an application |
| `record.rs` | `NotificationRecord` and its state (active, dismissed, expired, actioned) |
| `history.rs` | bounded in-memory history |
| `rate_limit.rs` | sliding-window limit per producer (the system principal is exempt) |
| `expiry.rs` | on-screen time by urgency and requested lifetime; critical notifications stay until dismissed |
| `ids.rs` | opaque, unique identifiers |
| `events.rs` | lifecycle event fan-out; events carry metadata only |
| `sink.rs` | `PresentationSink`: how Aurea System OSD in the Shell shows and withdraws notifications |
| `clock.rs` | injectable monotonic clock |

## Behavior

- **Policy.** `NotificationPolicy` from the API decides per notification: present, keep in the center only, or suppress. Critical notifications bypass Do Not Disturb. Only notifications the policy lets through reach the presentation sink; the others stay in the center history.
- **Ownership.** Only the producer or the system can dismiss a notification. Action identifiers are validated against the original notification; applications never supply a callback or command.
- **Locking.** State changes happen under one lock; the sink and event subscribers are called after it is released.
- **Authorization.** The Shell D-Bus adapter resolves the actual message-header sender to a pidfd-backed `ResolvedSessionBusCaller`, checks that the installed manifest declares `Notifications`, requests a session-scoped grant through the single session `PermissionBroker` (which invokes the existing Shell consent queue when needed), verifies the active grant, and re-checks that the process is alive before deriving the notification source. The client-supplied `app_name` is ignored. Identity or broker failure denies the operation; there is no shared unverified identity fallback. `NotificationManager` still enforces producer ownership, rate limits and notification policy.

## Transport (implemented)

The Shell owns one `NotificationManager` per session and exposes it on the session D-Bus as the standard `org.freedesktop.Notifications` (spec 1.2), so every application, Flatpak included, notifies through the usual Linux channel. Module: `aurea-shell/src/notification_bus/`.

- **Mapping.** `Notify` is translated into a `NotificationRequest`: markup stripped, title ≤ 256 and body ≤ 2048 characters, at most 4 labeled actions, `urgency=2` downgraded to Normal for apps, category hint mapped only to Communication/Download/General, timeout mapped to a lifetime.
- **Identity and consent.** The sender is resolved from the actual D-Bus message header through `LinuxSessionBusCallerResolver::resolve_with_peer`; the pinned process is checked before and after broker work. The first notification request triggers the existing explicit AureaOS consent flow for a session grant. If the manifest does not declare `Notifications`, the user denies/cancels, identity cannot be verified or the broker is unavailable, the request fails closed. No unverified shared producer identity is used.
- **Ids.** Numeric freedesktop ids are bound to their owner: only the owner can replace or close a notification. Replacement is now published before the previous notification is dismissed. If publication is rate-limited, rejected or suppressed, the previous notification remains intact. A replacement keeps its numeric freedesktop ID only when the old record is successfully dismissed; otherwise the new notification receives a fresh ID. Suppressed delivery returns an explicit `NotificationError::Suppressed` and never exposes a phantom ID.
- **Signals.** `NotificationClosed` (1 expired, 2 dismissed), `ActionInvoked` and `ActivationToken` (Desktop Notifications 1.3) are emitted from lifecycle events.
- **Click to focus.** A click on a notification body invokes the `default` action. Before it, the presentation layer asks the compositor for an `xdg_activation_v1` token and hands it to `NotificationManager::provide_activation_token`; the service emits `ActivationToken(id, token)` and then `ActionInvoked(id, "default")`. `aurea-notification-client` reports both as `NotificationEvent`s for the application's own notifications only, and Terminal answers by showing the tab and calling `xdg_activation_v1.activate`. Without a token (a presenter that has none yet, or a compositor without the protocol) only the tab changes and focus is left to the compositor. `ToastRequest::Invoke` now carries an optional `activation_token`, and the shell (`apply_toast_requests`) forwards it ahead of the action; an empty token is ignored. **Pending:** the compositor must obtain the token on click and fill the field; the notification center follows the same path.
- **Capabilities.** `body` and `actions` only.

## Presentation

The notification service is connected to the Shell: NotificationManager, NotificationBusSession, ToastSink, NotificationToastController and notification-center/settings controllers are created and attached in the Shell runtime. The Shell also exposes OsdController and Quick Settings controllers through the interaction channel. aurea-panel-raster contains the drawing builders for toasts, center, Quick Settings and OSD. However, the current native Wayland runtime does not yet provide Shell surface roles, a scene renderer or a consumer that draws these snapshots. The visual description below is therefore the product target, not evidence of a working end-to-end presentation path.

**Entrance motion.** A new toast slides in 36 px from the right while fading in (280 ms, cubic ease-out; fully opaque a little before the slide ends so text is never read translucent), and the cards below glide down into their slots instead of jumping. The curve and the stack shift are pure functions in `notification_toast_motion`; the toast controller remembers when each notification first appeared (a notification that is merely updated does not replay it) and exposes the progress with the snapshot, like the OSD fade. With "reduce motion" on, toasts appear settled. Removal is not animated yet: a dismissed card disappears and the ones below move up at once.

## Quick Settings tiles

The panel opened from the Dock's system container (volume, Bluetooth, network) starts with toggle tiles: **Do not disturb** first, **Airplane mode** beside it. Do not disturb sets the notification policy to priority-only. Airplane mode blocks or unblocks every radio through Linux rfkill (state from `/sys/class/rfkill`, changes through `/dev/rfkill`); it is shown as unavailable when the machine has no radio or a hardware switch holds one blocked. A tile that cannot work is drawn disabled, never as a working control. The Shell publishes tile state (`QuickTilesController`), the compositor draws it and sends clicks back; panel and tile geometry (`quick_tiles_layout`) is shared by drawing and input. Under the tiles sit two real sliders, **brightness** and **volume** (`QuickSlidersController`, `quick_sliders_layout`). The Shell service (`quick_sliders`) reads the display and audio backends only while the panel is open (immediately on opening, then every second), applies the level the user drags to and publishes what it reads back; a service that is missing (no backlight, no `wpctl`) is published as absent and its slider is not drawn. The compositor draws track and knob and tracks the drag (press on the track, motion, release; the drag survives leaving the row; a muted-volume drag unmutes; brightness never goes below 5 %). Clicking the speaker glyph mutes. Glyphs are Fluent symbols over the panel and follow the state (sun/low sun, speaker/low speaker/muted). The former placeholder rows (Night Shift, network, Bluetooth, media) were removed: they had no data and hard-coded Italian text, and an unavailable control must not look working. They return when their services exist. Sliders have not been seen on a real screen.

## Notification center

Win+N opens (and closes) the notification center: a panel on the right edge with everything not yet dismissed, newest first, including notifications that already left the screen or were held back by Do not disturb. Each row has a Fluent close glyph; "Clear all" in the header empties the center. A click outside closes it. The Shell publishes `NotificationCenterController` from `NotificationManager::center_entries()`; clicks come back as `CenterRequest`s (`remove_from_center`, `clear_history`). Panel and row geometry (`notification_center_layout`) is shared by drawing and input. The center shows the most recent entries that fit. The scroll state and wheel handling exist in `NotificationCenterController::scroll_by_pixels`; wiring the wheel in the compositor, grouping and the per-app settings page are not implemented.

**Per-app mute.** `NotificationManager::set_app_muted(app_id, bool)` turns an application's banners off: its notifications are kept in the center (`CenterOnly`) without a toast, while critical notifications and the system itself are still presented, as with Do Not Disturb. `muted_apps()` lists the ids for the settings page and for saving. Persistence of the list and its row in System Settings belong to the Shell and are not implemented yet.

**Toast buttons.** The toast stack's button is "Dismiss all" in English ("Chiudi tutte", "Alle schließen"…): it only closes what is on screen. The center's "Clear all" empties the history.

## Not implemented yet

The permission broker's dedicated `org.aureaos.PermissionBroker1` D-Bus interface and application SDK request/list/revoke client are not yet implemented. The current standard notification transport can trigger consent on first `Notify`, but applications do not yet have the complete general-purpose permission-management IPC surface. The full general-purpose `org.aureaos.PermissionBroker1` D-Bus interface and application SDK request/list/revoke client remain unimplemented; notification publishing currently uses the existing broker consent path directly.

Durable history, quiet-hours scheduling and grouping. The volume keys (XF86 audio raise/lower/mute) are consumed by the compositor, reported as `HardwareKey` facts and applied by the Shell (`hardware_keys`) to the default PipeWire output through `wpctl` (`aurea-system-status::WpctlVolume`, 5-point steps, changing the volume unmutes); the OSD shows the level read back from the audio service and nothing is shown if it cannot be reached. The brightness keys change the built-in display backlight in 5-point steps (never below 5 %): sysfs `/sys/class/backlight` is read (firmware, then platform, then raw device) and the change is written through systemd-logind `Session.SetBrightness`, so no root is needed; with no backlight (desktop PC) nothing happens and nothing is shown. External monitors (DDC/CI) are not handled. The `wpctl` and logind adapters have not been run on real hardware. The Fluent Airplane, Brightness High and Moon glyphs are mapped (`SymbolName::Airplane`, `DisplayBrightness`, `DoNotDisturb`) and the brightness OSD uses them; the Quick Settings tiles draw the Moon and Airplane glyphs as GPU textures over the panel (so they follow its animation; white on an active tile, dimmed when unavailable). Toasts and OSD have not yet been verified in a real session. History lives in memory only.
