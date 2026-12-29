<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Native compositor -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Clipboard bridge

Applications copy through `wl_data_device`: the data goes from one client to
another and never passes through the Clipboard service. The compositor owns
the session Clipboard, sees every selection change, and offers each copy to
the service's history. The code is `aurea-compositor/src/service/clipboard_bridge/`.

## Rules

| Rule | Where it is enforced |
| --- | --- |
| Nothing is read while history keeps nothing (disabled, or no service attached). The owner is not even asked. | `ClipboardBridge::process` (`history_capture_enabled`) |
| A selection marked sensitive (`x-kde-passwordManagerHint`, `application/x-aureaos-sensitive`, `application/x-nspasteboard-concealed-type`) is never read. | the bridge, and again in `ClipboardService::record_native_selection` |
| Only the types history retains are requested from the owner (`history_capture_mime_types`: text, uri-list, copied files, static images; at most 5). | the bridge |
| Reading happens on the history worker thread, with a 5 s idle timeout per read; the compositor loop never blocks on an application. | `SelectionStreamSource` |
| Size limits are the history policy's (`maximum_entry_bytes`) plus the Clipboard transfer cap; an oversize copy is dropped whole. | history engine, `SelectionStreamSource` |
| A copy replaced before it is read is not kept: several changes in one turn collapse into the last. | `SelectionPort::take_selection_change` |
| A type the owner refuses does not cost the others: only obtained types are queued. | the bridge |

## Flow

1. The compositor loop drains the selection change after each dispatch.
2. `Set { mimes }`: if history keeps something and the offer is not
   sensitive, the bridge asks the owner for each retained type
   (`read_selection`). Each answer is the read end of a pipe.
3. The read ends become one `SelectionStreamSource`, a lease that stays
   readable after a later copy replaces the selection, and go to
   `ClipboardService::record_native_selection`.
4. The history worker reads each type, applies the policy and stores the entry.

The live selection is never changed by the history: the copy is retained only.

## Connecting the service

```rust
compositor.attach_clipboard(Arc::clone(&clipboard_service));
```

`SelectionPort` abstracts the Wayland side (`WaylandCoreState` implements it),
so the rules are tested without a Wayland connection; the protocol path
(`take_selection_events`, `read_selection`) has its own real-client tests in
`aurea-wayland`.

## Not yet

- The compositor cannot set the selection itself (pasting a pinned history
  entry into an application).
- Primary selection and drag and drop.
- `ClipboardService` is attached by the composition root, which does not yet
  create one for the native session.

## Tests

`aurea-compositor/tests/clipboard_bridge/` (16) and, for the service entry
point, `aurea-clipboard/tests/unit/native_history_tests.rs`.
