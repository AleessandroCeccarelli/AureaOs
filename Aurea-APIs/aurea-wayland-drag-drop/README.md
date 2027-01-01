<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# aurea-wayland-drag-drop

Reusable application-side adapter for Wayland `wl_data_device` drag-and-drop.
It complements `aurea-wayland-clipboard`; both use the same standard data-device
protocol and can be owned by one application Wayland host.

## Host integration

1. Bind `wl_data_device_manager` with `ManagerData` from the host's Wayland
   registry and construct `WaylandDragDropClient::new(manager)` in the host
   event-loop state. Using its distinct user-data type lets an app delegate
   this adapter alongside `aurea-wayland-clipboard` without conflicting
   manager dispatch implementations.
2. Attach the active `wl_seat` with `attach_seat`.
3. Implement `DragDropHost` and invoke `delegate_aurea_drag_drop!(HostState)` so
   the adapter receives data-device, offer and source events.
4. On a real pointer press, retain its serial and the originating `wl_surface`.
   Call `start_drag` with those values, an optional drag icon surface, a
   `DragDataProvider`, and the supported actions. Never invent or reuse serials.
5. Drain `take_events` from the app event loop. On `Enter`, choose an advertised
   MIME type and call `accept`; on `Drop`, call `receive_to` with a
   `DragDataReader`, then call `finish_drop` after the worker reports a
   successful transfer. The lower-level `receive` method returns its raw pipe
   when an app needs custom streaming behavior.
6. On seat removal or host shutdown call `detach_seat`.

The provider writes one requested representation to a pipe on a worker thread.
The host remains responsible for application-level file permissions, path
validation, overwrite policy and UI. The adapter does not move files itself.
Source and destination transfers are streamed and bounded to eight concurrent workers; the
application decides how large a representation it is willing to provide or
consume.

For local files, `aurea-desktop-api::drag_drop::FileUriList` is a validated
`text/uri-list` provider. On the destination, pass
`FileUriListReader::new()` to `receive_to`, then inspect
`file_uri_list()` after the worker succeeds. The destination applies the
negotiated Copy or Move operation through its filesystem service; receiving a
URI list never changes the source files by itself.

All protocol proxies remain on the host's event-loop thread. The adapter owns
no socket, compositor, global selection, file manager or renderer.
