<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# aurea-wayland-clipboard

Reusable Rust client adapter for the standard Wayland `wl_data_device` Clipboard protocol.

## Ownership

- The compositor owns and routes the current selection through the standard Wayland protocol.
- Each application owns one `WaylandClipboardClient` inside its Wayland event-loop state.
- Applications may clone `WaylandClipboardBackend` and pass it to shared Human Interfaces text controls.
- The backend handle implements the technology-independent `aurea_desktop_api::clipboard::TextClipboardBackend` contract and only enqueues bounded-size text requests in a queue capped at four operations. All Wayland proxies and protocol operations remain on the host event-loop thread.
- This crate does not create a service, socket, second selection registry, history store, or permission system.

## Host integration

1. Bind `wl_data_device_manager` (version 1..=3) with `GlobalList::bind` on the host's own dispatch state and `QueueHandle`, then construct `(client, backend) = WaylandClipboardClient::new(manager)`. The crate deliberately does not own application dispatch.
2. On seat capability creation, call `attach_seat(qh, seat)`.
3. Implement `ClipboardHost` for the host state and invoke `delegate_aurea_clipboard!(HostState)`. It routes the data-device, data-offer and data-source events to the adapter: selection changes, send requests and cancellation need no further host code.
4. On each event-loop tick, call `dispatch_commands(qh, connection, &mut last_valid_input_serial)`. The adapter consumes the serial from the host's `Option` exactly once; supply only a serial captured from a real input event and do not fabricate or reuse it.
5. Unsupported MIME requests are rejected by closing the pipe without sending data (done by the adapter).
6. On seat removal or host shutdown, call `detach_seat()`.

When a new source replaces an existing source, the adapter retains the previous source payload until the compositor sends its `cancelled` event. This allows an already-started transfer to finish. A failed flush restores the previous active source.

The host keeps its own event queue and dispatch state. The crate depends only on `wayland-client` and the `aurea-desktop-api` contract; it uses no client toolkit. Drag and drop is deliberately not offered: offers that arrive with a drag are released immediately.

## Selection availability

The backend's `has_text()` value is an advisory snapshot for menu enablement. A current offer that exists but does not advertise a supported text MIME type makes Paste unavailable, even if a previously published local source is still waiting for its `cancelled` callback. The local-source fallback is used only when the compositor exposes no current offer to the source client.

## Transfer behavior

- Text MIME negotiation: UTF-8 plain text, plain text, and `UTF8_STRING`.
- Maximum text payload: 256 MiB per publication (enough for the whole scrollback of a terminal).
- At most four live or superseded source payloads are retained, with a 32 MiB aggregate payload ceiling. Older sources remain available only until the compositor reports cancellation so in-flight reads can finish; a new publication is rejected without replacing the current selection when the retention budget is exhausted.
- Receive timeout: 30 seconds.
- Reads run on a worker and check cancellation at bounded polling intervals.
- Publication is acknowledged after the source is installed and the Wayland request is flushed. The Wayland data-device protocol has no separate compositor ownership acknowledgement; this result must not be described as proof that a destination has read the data.
- Cut must delete the source selection only after this publication result succeeds and the originating editor is still current.

The Aurea Terminal Wayland host is the first source-integrated consumer: its host module implements `ClipboardHost`, delegates the protocol objects with `delegate_aurea_clipboard!` and forwards view requests to this adapter rather than maintaining a second transfer implementation. This does not make Terminal a Clipboard owner or grant it special behavior. Other Wayland application hosts must integrate the same shared adapter. Runtime verification remains outstanding.
