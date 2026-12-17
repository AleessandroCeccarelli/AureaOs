<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Clipboard Architecture

## Decision

AureaOS follows the system Clipboard model used by Windows and macOS: one session-wide clipboard exposed through the platform's standard application interface. On AureaOS, that interface is the Wayland data-device protocol, implemented by the compositor through Smithay.

**The Wayland compositor is the system Clipboard endpoint.** Applications publish MIME-typed selections and request compatible representations through the standard Wayland protocol. The compositor owns the current selection and routes transfers between clients. Applications do not connect to a private AureaOS clipboard socket, link a private clipboard SDK, or know which application supplied the current data.

The Terminal is an ordinary Wayland client. It must use the same standard protocol as every other application; it must not receive a special Clipboard transport.

## Required behavior

- One current selection per desktop session, managed by the compositor's Wayland data-device implementation.
- Standard MIME negotiation and streaming for text, images and other formats actually supported by both applications.
- Bounded transfers, cancellation when a source disappears or a selection is replaced, and no unbounded payload copies.
- Cut removes the source selection only after the application has successfully published it.
- Paste is requested by the destination application; the compositor does not simulate keystrokes or edit application documents.
- Native Wayland and Flatpak Wayland applications interoperate without an AureaOS-specific portal, socket, library or launcher injection.
- AureaOS first-party applications follow exactly the same application-facing protocol. Shared Human Interfaces controls may provide consistent Copy, Cut and Paste commands, but they are not another clipboard transport.
- XWayland interoperability is a separate compatibility requirement and must use the standard X11/Wayland bridge, not a second AureaOS clipboard service.

## Ownership boundary

**Smithay/compositor owns the live selection protocol state and transfer routing.** The Shell owns the desktop session lifecycle, not a second copy of the active selection. Applications own their document selection and source data. The compositor owns neither source nor destination documents.

There must not be a second in-process provider that mirrors the live Wayland selection, re-publishes API-owned offers, or becomes an alternate authority. There must not be a private Unix socket for ordinary Copy/Paste.

## Explicitly out of scope for the core Clipboard

The following are not part of the Windows/macOS-style basic Clipboard contract and are removed from the core design:

- A private AureaOS Unix IPC protocol and its per-session socket.
- A typed ApplicationClipboard transport that duplicates Wayland data-device operations.
- A parallel ClipboardService current-offer registry, client IDs, permission state or transfer broker when Smithay already owns the live Wayland selection.
- A dedicated Clipboard permission-consent workflow for ordinary Copy/Paste. The Wayland session boundary and compositor protocol rules govern basic access.
- Clipboard History, history persistence, capture workers, history UI, history settings and history-specific permission capabilities. These are optional product features, not prerequisites for a correct system Clipboard; they are removed from the current Clipboard scope.
- Application-specific Clipboard bootstrap, socket-path discovery, launcher capability injection and Terminal-only integration.

Do not reintroduce any of these as a workaround for missing standard Wayland behavior. If a future product requirement justifies an optional feature, it must be proposed separately and must not duplicate or replace the live selection.

## Migration and deletion order

The repository still contains the previous custom service and history implementation. This decision describes the target architecture; it does not claim that the old implementation has already been removed.

1. Make Aurea Terminal use the standard Wayland data-device protocol for Copy/Paste, with no aurea_clipboard startup context.
2. Ensure the shared AureaOS text controls use a Wayland-backed application interface or their existing Wayland surface integration; remove their dependency on the private ApplicationClipboard contract.
3. Keep Smithay's native selection source, offer negotiation, send/receive and client-disconnect lifecycle as the sole live data path.
4. Remove Shell startup of the Clipboard Unix socket, authenticated IPC server, Clipboard-specific permission broker/consent wiring and socket bootstrap.
5. Remove the duplicate ClipboardService provider, client/offer registry, transfer broker and history engine/store/UI/settings code once no production caller depends on them.
6. Remove obsolete Clipboard-only API contracts, dependencies, tests and documentation references. Do not remove generic application permission infrastructure used by other system services.
7. Update developer documentation to teach only the standard Wayland path.

## Completion criteria

- Two independent native Wayland applications can copy and paste text in both directions.
- Text copy/paste works between native and Flatpak Wayland applications in both directions.
- Supported image MIME representations negotiate and transfer correctly.
- Replacing a selection, closing the source application and cancelling a destination read do not hang the compositor or leave stale selections.
- Aurea Terminal uses the same standard path as every other application.
- No Clipboard-specific Unix socket, custom IPC bootstrap, duplicate live-selection provider, history subsystem or Clipboard permission-consent UI remains in the core.
- Build, CI, cross-client runtime and hardware verification are release gates. Source edits alone must never be reported as runtime completion.