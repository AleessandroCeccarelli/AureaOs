# AureaOS push notifications (UnifiedPush)

Local notifications (`org.freedesktop.Notifications`) are for applications running on this device. **Push** wakes an application that is *not* running, from a server. AureaOS follows the open **UnifiedPush** model: it is the *distributor* on the device, and the user picks the server. There is no central AureaOS service and no mandatory vendor.

## Flow

1. An application calls `Register(service, token, description)` on `org.unifiedpush.Distributor.aureaos`. `service` must be the bus name the caller really owns (checked with `GetNameOwner`).
2. AureaOS creates a random, secret topic and returns the endpoint `https://<server>/aurea-<32 hex>`. The application gives it to its own backend.
3. The backend POSTs to that endpoint. AureaOS listens to the server's JSON stream (ntfy-compatible), and calls `Message(token, bytes, id)` on the application (`/org/unifiedpush/Connector`). A sleeping application is started by bus activation.
4. The application shows what it wants through the normal notification API: push and notifications stay separate, so toasts keep one look.

## Design

`Aurea-APIs/aurea-push` is pure logic (no D-Bus, no screen); `Aurea-Shell/aurea-shell/src/push_bus` binds it to the bus.

| Module | Responsibility |
|---|---|
| `model`, `topic`, `server` | tokens/apps/endpoints, secret topics, https-only server address (http only for localhost) |
| `registrations`, `registration_file`, `registration_store` | the set, its text format, atomic storage under `$XDG_STATE_HOME/aureaos/push` |
| `ntfy`, `base64`, `backoff` | stream event parsing, binary payloads, reconnect delays (1 s to 5 min) |
| `transport`, `ntfy_http` | transport contract; HTTP streaming with silence detection and resume (`since=`) |
| `sink`, `manager` | delivery contract; `PushManager` (register, unregister, server change, dedupe, size limit) |
| shell `wire`, `distributor`, `delivery`, `session` | protocol names, methods apps call, callbacks to apps, bus ownership |

## Rules

- Only the owner of a token can re-register or remove it; another app cannot take it.
- A message is delivered once (last id kept) and resumed after restart; payloads over 64 KiB are dropped, never truncated.
- Changing server changes every endpoint; each app is told its new one (`NewEndpoint`).
- Default server is the public `https://ntfy.sh` until the user picks one; topics are unguessable but anyone running the server sees traffic metadata, which is why self-hosting is supported.

## Settings page

System Settings has a **Notifications** section (sidebar, after Sound) with Do Not Disturb (on = priority only), the push server address, and the applications registered for push, each with a Remove button. The Shell publishes a projection (`NotificationSettingsController`), the compositor draws it and sends clicks back as requests, and the Shell applies them (`notification_settings` module). The server address is an editable field: clicking it starts a `SettingsTextFieldController` edit (reusable single-line field of System Settings, in `aurea-desktop-api`); the compositor routes keys to it (Enter confirms, Esc or a click elsewhere cancels, Ctrl+Backspace deletes a word, Ctrl+A clears) and the confirmed text reaches the Shell as `SetPushServer`, which validates it with `PushServer::parse` and applies it with `PushManager::set_server`. A refused address shows a localized message and keeps the old server. If push is not running the page says so instead of showing dead controls. The sidebar itself is now clickable for every section; its geometry is shared by drawing and input (`settings_sidebar_layout`).

## Not implemented yet

an `Unregistered` callback when an app is removed; per-app mute; the Flatpak `org.freedesktop.portal.Notification` backend. The bus protocol names in `wire.rs` follow the UnifiedPush D-Bus specification as understood here and are verified only against our own test connector, **not yet against a real UnifiedPush application**; the page itself has never been seen on a real screen.
