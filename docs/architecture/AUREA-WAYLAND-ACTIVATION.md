<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Wayland Services -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# xdg_activation_v1

Lets an application ask for another toplevel to be raised, without allowing
focus stealing. Implemented in `Aurea-Platform/aurea-wayland/src/activation/`.

## Tokens

- 128 random bits (`/dev/urandom`), 32 hex characters. Never derived from a
  counter or the clock.
- Single use, 15 seconds of life, at most 16 live per client and 256 in total.
- Unknown, used, expired or empty tokens are ignored silently, as the protocol asks.
- A token that cannot be issued (budget spent, no random source) is announced
  as an empty string, which never matches.

## Two kinds

| | Issued by | Trusted when |
|---|---|---|
| Compositor token | `WaylandCoreState::issue_activation_token(app_id)` | always |
| Client token | `xdg_activation_token_v1.commit` | the cited serial was recently sent to that client (`record_input_serial`, fed by the seat; 10 s, 32 per client) |

The notification flow: the user clicks a toast, the compositor issues a
compositor token, the shell passes it with the `ActivationTokenRequest` to the
notification service, which hands it to the application as `XDG_ACTIVATION_TOKEN`.

## What the Wayland layer does not do

It never focuses a window. A redeemed token becomes an `ActivationRequest`
(surface, app id, origin, `trusted`) that the window policy drains with
`take_activation_requests()`. An untrusted request should at most mark the
window as wanting attention. At most 64 requests wait; the oldest is dropped.

## Not done

- The seat records serials for key and button presses (see `AUREA-WAYLAND-SEAT.md`) but nothing feeds it yet: client
  tokens are untrusted for now (the safe default).
- The link from surface to `WindowId` is the window bridge, see `AUREA-WINDOW-BRIDGE.md`; no real client has exercised it yet.
- Tests are in `tests/activation/` (store, input proof, secrets, core API);
  the protocol glue is compiled but not exercised by a real client.

## Window policy (`aurea-windowing`, `manager/activation.rs`)

`WindowingService::request_activation(window, trusted)`:

| Request | Effect |
|---|---|
| trusted | its workspace becomes active, it is restored if minimized, raised and focused |
| untrusted | focus, workspace and minimized state stay as they are; the window is marked as wanting attention |
| window already focused | nothing changes |
| unknown, or hidden by its client | `UnknownWindow` |

The attention mark is cleared when the window gets focus or is removed.
`requests_attention`, `windows_requesting_attention` and `clear_attention`
expose it to the shell (taskbar and dock highlight). Tests:
`aurea-windowing/tests/unit/activation_tests.rs`.
