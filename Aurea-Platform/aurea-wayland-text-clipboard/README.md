# AureaOS Wayland Text Clipboard Adapter

This crate implements Human Interfaces' `TextClipboardBackend` using the
standard Wayland data-device protocol through Smithay Client Toolkit (SCTK).
It is a client-side adapter, not a daemon, IPC endpoint, portal, or selection
store. Smithay/the compositor remains the sole owner of the live selection.

## Host integration

The application owns its Wayland event loop and stores one shared adapter
instance in its dispatch state:

```rust
use std::sync::Arc;
use aurea_human_interfaces::controls::text::{TextClipboardBackend, TextEditor};
use aurea_wayland_text_clipboard::WaylandTextClipboard;

let clipboard = Arc::new(WaylandTextClipboard::<AppState>::bind(&globals, &qh)?);
let backend: Arc<dyn TextClipboardBackend> = clipboard.clone();
let editor = TextEditor::new(backend);
```

The host forwards these protocol lifecycle events to the same adapter:

- On seat creation, call `attach_seat`.
- On keyboard or pointer press, call `set_input_serial` with the real Wayland serial.
- On focus loss, call `clear_input_serial` and cancel the focused editor's pending paste.
- On the data-device selection callback, pass the current `SelectionOffer` to `set_selection`.
- On data-source send, pass the source and `WritePipe` to `send_request`.
- On data-source cancellation, call `source_cancelled`.
- On seat removal, call `detach_seat`.

The application must delegate SCTK's data-device dispatch to
`DataDeviceManagerState` and implement SCTK's `DataDeviceHandler`,
`DataOfferHandler`, and `DataSourceHandler` callbacks. The adapter exposes
small forwarding methods so each application retains ownership of its own
Wayland dispatch state.

## Guarantees and limits

- Standard text MIME offers: UTF-8 `text/plain;charset=utf-8`, `text/plain`,
  and `UTF8_STRING`.
- Maximum text payload: 16 MiB.
- Read deadline: 30 seconds, checked in 100 ms slices so cancellation is
  observed promptly.
- At most eight concurrent source-write workers.
- Wayland protocol objects and queue handles stay on the owning event-loop
  thread; only owned pipes and payload bytes move to workers.
- Input serials are accepted only from real input callbacks and invalidated
  when focus or seat ownership ends.
- The adapter does not implement Clipboard History or XWayland bridging.

The crate is source-integrated with Aurea Terminal. Runtime interoperability
between independent applications remains a release verification requirement.
