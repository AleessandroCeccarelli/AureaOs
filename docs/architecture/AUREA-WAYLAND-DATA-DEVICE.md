<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Wayland Services -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Clipboard on the Wayland side: `wl_data_device_manager`

`Aurea-Platform/aurea-wayland/src/data_device/` implements the selection
(copy and paste) of the core protocol, version 3. It is the compositor end of
the client adapter in `Aurea-APIs/aurea-wayland-clipboard`.

## How a copy travels

1. The application creates a `wl_data_source`, offers its mime types and calls
   `wl_data_device.set_selection(source, serial)`.
2. The serial must be a key or button press recently sent to that client (the
   seat records them). Otherwise the request is refused quietly and the source
   gets `cancelled`: a background program cannot overwrite the clipboard.
3. The new source becomes the one selection; the previous source is
   `cancelled`. The client that has keyboard focus is offered it (a
   `wl_data_offer` listing the mime types). A client gaining focus is offered
   the existing selection.
4. A paste is `wl_data_offer.receive(mime, fd)`: the request is forwarded to the
   owner, who writes into `fd`. Only mime types the source offered are forwarded.

## For the Clipboard service

| Call | Use |
|---|---|
| `selection_info()` | owner and mime types of the current selection |
| `take_selection_events()` | `Changed { owner, mimes, generation }` / `Cleared`, oldest first (bounded, 1024) |
| `read_selection(mime)` | a socket to read the owner's data from |

`read_selection` only asks the owner; the data arrives when the owner's client
runs. Read from a worker thread with a timeout, never from the compositor
loop. Which mime types to read, how much to keep, and what to leave out
(passwords marked sensitive, for example) is the service's policy: this layer
captures nothing by itself.

## Limits and rules

- At most 64 mime types per source (255 bytes each, no control characters) and
  64 live sources per client; a client past the source limit is disconnected.
- Offers after a source became the selection are a protocol error.
- Setting a source that belongs to another client is a protocol error.
- Destroying the owning source, or disconnecting, clears the selection.

## Not done

- Drag and drop: `start_drag` cancels the source immediately.
- The compositor cannot yet set the selection itself (needed to paste a pinned
  history entry).
- Primary selection (`zwp_primary_selection_device_manager_v1`) and
  `ext_data_control_v1`.
- Tested end to end with a real `wayland-client` in
  `tests/protocol/clipboard.rs`.
