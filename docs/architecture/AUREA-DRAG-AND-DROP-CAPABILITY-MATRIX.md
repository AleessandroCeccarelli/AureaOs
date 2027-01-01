<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Drag and Drop Capability Matrix

**Status:** product requirements and current implementation inventory. The compositor transports offers and selected MIME representations; applications own the meaning of the data and filesystem changes.

## macOS behavior to match

Apple documents drag and drop as a general data interaction: files and folders can be moved or copied, images can be inserted into other apps, and text can move within documents. Option requests a copy. Finder also documents Command-drag for moving items to another disk. Apps can transfer file URLs or provide a file promise when the file will be created asynchronously; promised-file work should run away from the UI thread.

| User capability | AureaOS owner | Repository state |
| --- | --- | --- |
| Drag data between apps with MIME negotiation | Wayland plus application APIs | `wl_data_device` lifecycle and `aurea-wayland-drag-drop` adapter exist; applications still need to adopt them. |
| Drag local files and folders as URI lists | Shared Desktop API, then Fides and other apps | `text/uri-list` value/provider/reader contract added; no Fides implementation exists yet. |
| Choose copy or move and report the resulting action | Compositor negotiates; destination performs the operation | API and Wayland action negotiation support copy, move and ask. Modifier policy and file-operation semantics are not yet integrated. |
| Move within a filesystem, copy across filesystems, explicit copy override | Fides filesystem operation manager | Not implemented. The compositor must never rename or copy files itself. |
| Drag text, images and application-specific objects | Source and destination apps | Generic MIME streaming is available; app integration is outstanding. |
| Export content that does not exist as a file yet | Source app and destination app | No shared file-promise contract yet. Wayland MIME streaming can carry a generated representation, but apps must coordinate its name, type, lifetime and completion. |
| Multi-item drags | Source and destination apps | Generic providers can advertise arbitrary representations; typed local file lists are now bounded and support multiple paths. |
| Hover over folders, auto-open, preview drop target, and cancel safely | Fides UI and Shell policy | Not implemented. |
| Drag to desktop, Dock, Trash, app launchers, and other system destinations | Fides, Shell, and destination apps | Some separate launcher-to-Dock reorder behavior exists; general data drop targets do not. |
| Large transfers remain responsive and expose progress/errors | App transfer manager and UI | The Wayland adapter streams through bounded workers. The shared API has no common progress/cancellation contract yet. |
| Accessible alternatives to drag-only operations | Each app, with shared input/accessibility APIs | Required by the accessibility baseline; each file operation needs keyboard/menu alternatives. |

## Ownership and protocol rules

Wayland's data-device protocol introduces a source, advertises MIME types, routes enter/motion/leave/drop, negotiates actions, and streams a selected representation through a file descriptor. It does not interpret a URI list or move a file. The destination must perform the chosen copy/move operation and finish the protocol transfer.

For file drags, `text/uri-list` carries local file references. `FileUriList` validates absolute local paths, percent-encodes path bytes, rejects remote hosts, and bounds the encoded list and item count. It is a transport contract only; applications must still apply filesystem authorization, conflict handling, volume policy, atomicity, and user feedback.

## Implementation sequence

1. Keep file URL encoding and parsing in the shared Desktop API.
2. Implement Fides source and destination adapters around `FileUriList`, with explicit copy/move policy and safe filesystem operations.
3. Add source/destination examples in real first-party apps and verify cross-application compatibility.
4. Add modifier-to-action policy in the compositor and coordinate it with destinations; choose AureaOS key semantics deliberately.
5. Add asynchronous promised-file exports, transfer progress/cancellation, hover-open behavior, Shell targets, Trash, and keyboard alternatives.

## References

- [Apple: Drag and drop items on Mac](https://support.apple.com/en-gb/guide/mac-help/mh35852/mac)
- [Apple: Organise files in folders on Mac](https://support.apple.com/en-gb/guide/mac-help/mh26885/27/mac/27)
- [Apple: Supporting drag and drop through file promises](https://developer.apple.com/documentation/appkit/supporting-drag-and-drop-through-file-promises)
- [Wayland protocol specification: data device and actions](https://wayland.freedesktop.org/docs/html/apa.html)
- [Wayland protocol model: data negotiation and transfer](https://wayland.freedesktop.org/docs/book/Protocol.html)
