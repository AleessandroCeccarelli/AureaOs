<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Clipboard Architecture

## Ownership

AureaOS owns one session-wide Clipboard provider. It is not implemented inside an application and does not belong to Terminal, Human Interfaces or any other individual client.

- **ClipboardService** is the single in-process authority for the active offer, MIME metadata, client grants and transfer lifecycle.
- **Shell** creates the provider once per desktop session and owns its lifetime.
- **Compositor** leaves native client selections and their lifetime entirely to AureaOS Wayland protocol implementation. It publishes only compositor-originated provider offers through the standard Wayland data-device state.
- **Desktop API** defines the shared application-facing contracts. It does not own the active selection.
- **Applications** are clients. They publish and request data using the same system path; no application may create a second Clipboard provider.

The data path is:

`Application A → Wayland wl_data_device → Application B` (ordinary copy/paste); compositor-originated AureaOS offers use the separate bounded provider read path.

## Protocol and transfer rules

- Native Wayland and Flatpak Wayland clients use the standard `wl_data_device` protocol.
- MIME types are validated and negotiated against the source offer.
- Payloads served by ClipboardService (including compositor-published provider-owned offers and AureaOS application API reads) are streamed in bounded chunks (64 KiB), with a 256 MiB transfer ceiling and a 30-second idle timeout. Native application-to-application Wayland selections remain on the direct Wayland data-device path and are not relayed through these provider limits.
- Transfer workers must not block the Wayland event loop.
- Replacing an offer, revoking access, cancelling a read or disconnecting a source must terminate affected transfers and release source ownership.
- Clipboard selection and drag-and-drop remain separate protocol concerns.
- XWayland compatibility is a separate integration requirement; it must not introduce another Clipboard authority.

## Compositor integration

The AureaOS compositor owns the Wayland data-device protocol state. AureaOS's `SelectionHandler` adapts that state to the shared provider:

1. Native application selections are owned and tracked by the compositor; `new_selection` does not mirror them into `ClipboardService`.
2. Native application-to-application paste is forwarded directly through the compositor's selection source to the requesting Wayland client.
3. Provider selection-change notifications are consumed on the compositor event loop only for offers created by the trusted in-process AureaOS provider.
4. Those provider-owned offers are published into the Wayland data-device state with their generation-aware offer ID and served through the bounded provider read path.
5. Provider client grants apply only to compositor-originated AureaOS offers. They do not gate or relay ordinary native Wayland paste.

The compositor does not edit application documents or simulate keyboard input. Selection remains owned by the source application; transfer is owned by the Clipboard path.

## Shared application-side Wayland adapter

The reusable client-side implementation lives in `Aurea-APIs/aurea-wayland-clipboard`. It is not another Clipboard authority or session service:

- `aurea-desktop-api` defines the technology-independent `TextClipboardBackend` contract and completion types.
- Human Interfaces consumes that contract without depending on a client toolkit, Wayland proxies or the application event loop.
- Each Wayland application host owns one `WaylandClipboardClient` inside its own event-loop state and may pass the thread-safe `WaylandClipboardBackend` handle to shared text controls.
- The host binds `DataDeviceManagerState`, attaches the data device to its seat, forwards selection and data-source callbacks, drains queued operations and supplies a genuine input serial.
- Outgoing source data is served only for the advertised text MIME types, using bounded worker transfers. Incoming selection data is received through the current `SelectionOffer` and applied by the originating text control.
- The publication completion result means that the host installed the source and flushed the Wayland request. The protocol does not provide a separate compositor acknowledgement that a destination has accepted or read the offer.

The Terminal's Wayland host now consumes this shared adapter as an ordinary Wayland client. Its local Clipboard module is limited to delegating the protocol objects, dispatching queued requests and adapting the existing view's copy/paste requests; MIME transfer, worker limits, source replacement and serial consumption remain in the shared crate. This is the first host integration, not a Terminal-specific transport or Clipboard authority. Other first-party Wayland hosts must use the same adapter or an equivalent standard Wayland client implementation.

## Authorization status and remaining work

Native application selections are not registered in the AureaOS provider. A Wayland client is mapped to a provider-issued ID only when it requests a compositor-originated AureaOS offer. That session-level capability is not proof of installed-application identity and does not authorize or block ordinary native Wayland paste. Trusted installed-application attribution and per-application policy remain prerequisites for any future protected non-Wayland Clipboard API; they must not be inserted into the standard data-device path.

The `ApplicationClipboard` API and the authenticated IPC are started by Shell (`Aurea-Shell/aurea-shell/src/clipboard_ipc/`, 18 Dec 2026) at `$XDG_RUNTIME_DIR/aureaos/clipboard.sock` (directory mode 0700). Each application process owns one Clipboard session (PID plus procfs start time) that outlives the short per-request connections of the SDK; the offer it published is retired when it replaces or clears it, or when the process exits (periodic sweep). Caller identity comes from `SO_PEERCRED`, logind and the installed-image application manifest; copying is allowed for applications that declare it, reading requires user consent through the Shell consent surface. Status: the IPC crate tests pass (70) and the Shell compiles, but none of this has been exercised in a running AureaOS session yet; the compositor path and a real `wl_data_device` round trip still need verification on Fedora/AureaOS.

Clipboard History is not part of this implementation task. It remains disabled and has no active UI or persistence configuration.

## Application behavior

Every application is an ordinary Clipboard client. Human Interfaces may standardize Copy, Cut and Paste command semantics, selection behavior and menu availability, but it is not a second transport or owner. Terminal receives no special Clipboard implementation or privilege; it uses the same Wayland path as every other application.

## Windows 11 continuity

AureaOS' Clipboard follows Windows 11 so people coming from other systems keep what they know: `Ctrl+C` / `Ctrl+X` / `Ctrl+V`, the alternates `Ctrl+Insert` (copy), `Shift+Delete` (cut) and `Shift+Insert` (paste), and Cut/Copy/Paste in context menus. There is **no primary selection and no middle-button paste**: selecting text never changes the Clipboard and the compositor does not advertise `wp_primary_selection`. Text controls resolve the chords through `MenuCommand::from_key_event` and `MenuCommand::from_edit_key`. The Terminal adds Windows Terminal behaviour: plain `Ctrl+C` copies and clears the selection when text is selected and stays the shell interrupt otherwise; `Ctrl+Shift+C/V` remain as aliases.

Clipboard History (19 Dec 2026): the Shell (`Aurea-Shell/aurea-shell/src/clipboard_history/`) owns an opt-in, in-memory history engine; the choice is saved in `$XDG_CONFIG_HOME/aureaos/clipboard-history.conf` and defaults to off. Nothing copied is written to disk, and turning history off forgets what was kept. Because applications copy through `wl_data_device`, the compositor reads the text of a new native selection once (bounded to 1 MiB and 2 s, `server/selection_history.rs`) and hands it to the service as a history copy; selections marked by password managers (`x-kde-passwordManagerHint`) are never read. Only text is retained for now.

Launcher flyout (19 Dec 2026): a Fluent clipboard button at the top-right of the Launcher opens a Windows 11 style panel on its right with the history entries, a Fluent delete button that clears the history and, while history is off, a call to action that turns it on. Clicking an entry makes it the live selection (so `Ctrl+V` works in every Wayland client) and inserts it into the focused text target through the Shell text-insertion path, with no synthetic keys. Layers: `aurea-desktop-api` (`desktop_interaction/clipboard_history_panel.rs` controller, `clipboard_history_layout.rs` geometry and hit testing), Shell (`clipboard_history/panel_projection.rs`, `paste.rs`, `runtime/clipboard_panel.rs`), compositor (`artwork/launcher_clipboard.rs`, `snapshots/clipboard_flyout.rs`, `compositor/clipboard_flyout_input.rs`). Labels come from `ClipboardHistoryText` in Human Interfaces (12 languages).

`Win+V` (Super+V, no other modifiers) opens the Launcher with the flyout, or closes the flyout when the Launcher is already open (`ShortcutAction::ShowClipboardHistory`). The flyout never outlives the Launcher.

Keyboard and pointer share one highlight: hovering a row or the delete button lights it, and with the flyout open `Up`/`Down` move the selection, `Enter` pastes (or activates the selected button), `Delete` removes the selected entry and `Esc` closes the flyout first. The on/off choice is also a switch in Settings > Privacy & security (`clipboard_history_layout::settings_row_rect`, `system_settings/clipboard_privacy.rs`).

Not done yet: image and file entries, and persistence across restarts. The compositor part has not been run on a real session.

## Curating the history: pins, search and the assistant (27 Dec 2026)

Three additions sit in the history engine (`aurea-clipboard/src/history/curation.rs`) and reach the panel through the Shell. None of them changes the on-disk format or the IPC wire format: the marks are session state.

- **Pinned entries.** Up to `MAX_PINNED_ENTRIES` (25). A pinned entry survives retention expiry, the entry limit (it is not counted against it) and the panel's "Clear". Deleting the entry, clearing everything (`clear`) or turning history off forgets the pin: privacy wins over convenience. The store contract takes the protected ids (`delete_expired`, `enforce_entry_limit`, `clear_except`). The hard session bounds of the in-memory store still win over a pin.
- **Search.** `ClipboardService::search_history(query, limit)` matches the text preview case-insensitively and lists pinned entries first. The flyout carries the typed text (`ClipboardHistoryPanelController::set_search_query`, at most 64 characters, dropped when the flyout closes) and the Shell publishes the matching entries.
- **Assistant door (Aurea Intelligence).** Nothing in the history is visible to the assistant by default. The user shares single entries (`set_history_shared_with_assistant`) and `assistant_history()` returns only those. The service does not authorize the caller: the IPC broker must still require consent and the `ClipboardHistoryRead` capability, and remote processing stays behind the separate `AiRemoteProcessing` capability. Taking an entry back, deleting it, clearing or turning history off ends the sharing.

Panel contract: `ClipboardHistoryPanelRequest::TogglePin(id)` and `Search`; entries carry `pinned`; `Clear` now keeps pinned entries. Pending: the compositor must draw the pin button and the search box and send these requests; the pins do not survive a restart yet (the history store is in memory by design).

## Scope of the standard path

- **All Wayland applications, Flatpak included.** The Flatpak sandbox exposes the Wayland socket, so `wl_data_device` works for sandboxed and unsandboxed applications alike. The IPC socket in the runtime directory is not visible inside a sandbox and is only for applications using the AureaOS API.
- **No X11 and no XWayland.** AureaOS is Wayland-only (`tools/iso/BUILD-STRATEGY.md`); there is no X11 selection bridge, and X11 applications are out of scope.
- **Context menus.** Human Interfaces text controls build the shared Cut/Copy/Paste context menu (`TextEditor::context_menu_model`); the Terminal has its own right-click menu (Copy only with a selection, Paste, Find, Clear scrollback). Both reach the Clipboard only through the standard Wayland adapter.

## Verification status

The provider, Shell ownership and compositor bridge are source-integrated. No build, test, CI, ISO or cross-application runtime verification has been performed in this work session. Source integration must not be reported as runtime completion.
