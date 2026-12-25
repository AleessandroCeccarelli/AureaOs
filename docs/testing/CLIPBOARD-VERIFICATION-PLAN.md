<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Clipboard — Verification and Data-Lifecycle Test Plan

## Purpose

This plan defines the security, correctness, privacy and resilience evidence required before Clipboard is considered production-ready. It follows each datum from the producing application to the receiving application and, where explicitly permitted, through history storage.

A passing unit test is necessary but not sufficient. Protocol interoperability, desktop integration and hardware/session behaviour must also be verified on Fedora.

## Data lifecycle and trust boundaries

1. **Acquire:** an application or Wayland client advertises MIME representations and provides their bytes through a bounded stream.
2. **Protocol mediation:** ordinary application copy/paste is mediated by legacy compositor backend's standard Wayland `wl_data_device` protocol. AureaOS-specific protected APIs, if enabled in a future separately scoped feature, require their own authenticated identity and PermissionBroker path.
3. **Validate:** reject malformed MIME identifiers, unsupported representations, invalid source leases, oversized chunks, empty/invalid streams and stale offer identifiers. Never silently truncate.
4. **Publish:** the live offer becomes the single authoritative selection. History capture is an independent best-effort operation and must not block or break copy/paste.
5. **Classify:** only explicitly trusted `General` content may be considered for history. `Sensitive`, `Ephemeral`, unknown and unclassified native Wayland offers fail closed.
6. **Capture and retain:** a bounded worker reads an immutable source snapshot, applies MIME and byte policies, and submits an atomic history record.
7. **Read and paste:** the destination requests a specific MIME representation through Wayland. For an application-owned selection, legacy compositor backend forwards the request directly to the live source with `SelectionSource::send`; AureaOS must not relay or gate this standard transfer through its provider.
8. **Replace, clear or exit:** legacy compositor backend replaces or clears the live Wayland selection; source and destination disconnects close their protocol transfers. Any optional history capture is independent and must never affect live copy/paste.

## Required test suites

### A. Acquisition and validation
- Valid UTF-8 text, plain text variants, PNG and supported MIME negotiation.
- Multiple advertised MIME types; selection of the requested representation.
- Invalid MIME syntax, duplicate/unsupported MIME types and malformed offers.
- Empty payload, zero-length chunks, oversized chunks and aggregate payload over policy limit.
- Source disappears, becomes invalid, panics, blocks or returns a transport error.
- A Wayland source advertises a MIME type but never writes to the receive fd; the idle timeout must terminate the worker, and a subsequent copy/paste must still succeed.
- Offer replacement while a read or history snapshot is in progress.
- Confirm that acquisition does not synchronously block the compositor/event loop.

### B. Data integrity and paste
- Byte-for-byte round trip for text, PNG and GIF on the live selection path.
- Large payloads split into bounded chunks with no missing, duplicated, reordered or silently truncated bytes.
- Correct MIME is delivered to the requesting application; unsupported MIME and stale offer IDs fail explicitly.
- Concurrent readers receive the same immutable offer generation.
- A replacement affects new reads and cancels old-generation reads without corrupting the new offer.
- Recipient disconnect and cancellation terminate the transfer and release resources.
- Integration test: copy in Wayland application A, paste in B; repeat in the reverse direction and across independent first-party/third-party clients. Confirm the transfer uses the native data-device path, not a provider relay.

### C. Classification and sensitive data
- Default offer classification is Sensitive unless a trusted producer explicitly marks it General.
- Sensitive and Ephemeral text, image, GIF, credential-like and unknown content never enters history.
- Native Wayland offers without trusted classification are excluded.
- Password-manager, passkey, private-key and payment-data workflows must be tested with synthetic fixtures only; never put real secrets in test logs or fixtures.
- Binary formats must never create text previews. Text previews are UTF-8 validated, bounded and sanitized.
- AI, diagnostics, telemetry and crash reporting must not receive clipboard contents implicitly.

### D. Wayland client isolation and lifecycle
- Requests are associated with the exact requesting Wayland `ClientId`; never infer the requester from keyboard focus.
- A disconnected owner or destination closes its native transfer and releases the associated protocol resources.
- One client's disconnect must not corrupt another client's active selection or subsequent paste.
- Stale compositor-owned offer IDs, if an internal system offer is published, must fail closed rather than resolve to a replacement payload.
- Do not apply AureaOS-specific per-application grants to ordinary `wl_data_device` copy/paste.
- Any future protected non-Wayland Clipboard API requires a separately reviewed authenticated transport and production PermissionBroker; it is not part of this verification gate.

### E. Loss, failure and recovery
- History queue saturation drops only the history candidate; live copy/paste remains usable.
- Source failure, worker panic, storage full, transaction failure and archive corruption do not erase the current live offer.
- Failed or partial history writes leave no visible partial entry.
- Clear racing with capture cannot repopulate history with pre-clear data.
- Retention and entry/byte limits remain enforced after failures and restart recovery.
- Session-only history is unavailable after session end; durable history is restored only when a reviewed durable backend is configured.
- No silent RAM fallback when durable storage fails. Report degraded/unavailable history state separately from live clipboard status.

### F. Image and animation formats
- Test MIME negotiation and byte integrity independently for `image/png`, `image/gif` and every subsequently approved format.
- Validate format signatures and decoder behaviour before any preview, thumbnail or transformation is introduced.
- Enforce limits on compressed bytes, decoded dimensions, frame count, total decoded pixels and processing time to mitigate decompression/resource-exhaustion attacks.
- Do not decode image/GIF data on the compositor thread.
- Until a format is explicitly admitted by the history policy, it may still be supported for live copy/paste while remaining excluded from history.

## Bounded transfer deadlines

- A complete IPC request frame (header plus payload) must respect one shared absolute deadline; drip-fed bytes must not extend it.
- A complete IPC response (status, length and payload) must respect one shared absolute deadline; slow readers must not extend it with partial progress.
- Each compositor-to-client Wayland pipe chunk (up to 64 KiB) must respect one absolute deadline across all partial writes; periodic one-byte consumption must not reset the deadline.
- Cancellation must still interrupt an active chunk, and the next chunk must receive a fresh bounded deadline.

## Current implementation boundary (must remain explicit)

The history capture allowlist currently includes plain UTF-8 text variants and `image/png`; it does **not** include `image/gif`. GIF can be transported as a live MIME offer, but the history engine must not retain it until a deliberate policy and resource-limit review approves it. Current PNG capture preserves the offered bytes; it does not yet claim full PNG structural/decoder validation.

The existing test module already covers client lifecycle, permission changes, cancellation, stale offers, bounded streaming, source failure/panic, stable history snapshots, sensitive-content exclusion and persistence-mode mismatch. Additional tests in this change cover byte-for-byte live PNG/GIF paste and the current history boundary (PNG eligible, GIF excluded, Sensitive PNG excluded).

## Classic Wayland copy/paste is the primary system path

The Dock history panel is an optional utility surface. It is not part of the ordinary copy/paste transaction and must never be required to use the clipboard.

The live selection path has priority:
- `Ctrl+C` asks the focused control/application to publish its current selection through the standard Wayland data-device source.
- `Ctrl+X` performs the focused application's cut operation when that control supports editing.
- `Ctrl+V` requests the current live selection and negotiates the MIME type with the focused destination.
- Context-menu Copy, Cut and Paste must dispatch to the same focused application/control semantics as their keyboard equivalents.
- Copy in one Wayland client and paste in another must work without opening the history panel or enabling history.
- Replacing the live selection must make the new offer available to subsequent paste requests. A read already bound to the previous generation must either finish under its valid lease or fail explicitly; it must never return bytes from a different offer.
- If optional history is disabled, full, slow, unavailable, or its snapshot/store worker fails or panics, the live Wayland offer must still publish and remain readable.
- Clearing history must not clear the current live selection.

Every application, including Aurea Terminal, is an ordinary Wayland data-device client. No Terminal-specific Clipboard provider, IPC bootstrap or transfer adapter belongs in this system path.

### Fedora manual verification sequence

1. Disable Clipboard History. Copy a text selection in one native application and paste it into another using only `Ctrl+C` and `Ctrl+V`.
2. Repeat in the reverse direction, then repeat with a third-party native Wayland application.
3. Repeat with multi-MIME content (for example text plus HTML) and confirm that the destination receives its preferred advertised representation.
4. Repeat with a PNG selection and verify byte integrity; verify GIF remains live-transfer-only and is not retained in history.
5. Keep a paste transfer active while the source replaces its selection; confirm cancellation/freshness behaviour and that the next paste receives only the new offer.
6. Enable history and repeat the same operations. Confirm that the Dock panel is not involved in normal paste and that selecting an older history item changes the live selection only after the user explicitly chooses it.
7. Force history storage unavailable and repeat copy/paste. Confirm no user-visible failure in the live path.
8. Clear history while retaining a current live offer, then paste that offer successfully.
9. Test empty selection, source/client disconnect, destination disconnect, permission denial and session shutdown.

Record the exact applications/toolkits and MIME types used. A test with two AureaOS-owned components alone is not sufficient evidence of third-party interoperability.

## Release gates

Clipboard must not be described as fully production-ready until:
- all unit and adversarial tests pass locally on Fedora;
- protocol and cross-application integration tests pass with at least two independent clients;
- compositor-thread non-blocking behaviour and cancellation/resource cleanup are verified;
- the shared `aurea-wayland-clipboard` client adapter is covered for bounded queue admission, MIME validation, valid-serial publication, source replacement, cancellation, transfer timeout, worker saturation, and retained-source count/aggregate-memory limits (including rejection that preserves the current selection and budget recovery after `cancelled` callbacks);
- at least one first-party Wayland application host is source-integrated with the shared adapter through the standard `wl_data_device` protocol objects, without adding an application-specific Clipboard owner (the Terminal host is the first integration; runtime verification remains outstanding);
- persistent storage recovery and failure injection are tested against the approved durable backend;
- MIME/image validation and resource-exhaustion limits are implemented for every retained binary format;
- the context-menu Copy/Cut/Paste actions are connected to the focused target and tested end-to-end;
- the documented IPC and permission model matches the actual shipped implementation.

## Test execution and reporting

Run the focused crate tests on Fedora after pulling the branch, then run the relevant workspace checks and hardware/session integration scenarios. Record the exact toolchain, commit, commands, results and any skipped tests. Do not treat GitHub CI status as a substitute for Fedora verification. Never claim tests passed unless they were actually executed.


## Additional tests added on main

Additional coverage now verifies: history snapshot panic and history-store insertion failure do not interrupt live copy/paste; partial payload followed by source failure ends in a Failed event rather than successful completion; malformed MIME identifiers are rejected; oversized history candidates are dropped without truncation; text context-menu Cut/Copy/Paste enabled states follow focused-control capabilities; folder-background Paste is enabled only for a capable destination; and the shared Ctrl+X/Ctrl+C/Ctrl+V shortcuts remain canonical.

These tests exercise API contracts and menu models. They do not prove that the rendered menu is connected to the live service. Runtime application-menu integration still requires authenticated IPC and dispatch back to the application that owns the focused control. The compositor must not inspect or infer private client content.


## Current native Wayland selection path

The compositor does not observe or mirror native Wayland selections into `ClipboardService`. legacy compositor backend alone owns their selection state and lifetime. In `receive_selection`, a live source is forwarded directly through legacy compositor backend's `SelectionSource::send`. The normal `wl_data_device` path does not depend on provider grants, a custom Unix socket, `ApplicationClipboard`, keyboard-focus inference or an AureaOS relay worker. Provider registration is reserved for a recipient reading a compositor-originated AureaOS offer.

Provider-originated internal offers are a separate compositor-owned selection path. Their `ClipboardOfferId` is carried as legacy compositor backend selection user data; `send_selection` uses the exact requesting `ClientId` supplied by the pinned legacy compositor backend fork and performs a bounded provider read. This path must not be confused with ordinary application-owned selections.

The provider's lazy Wayland-client registration is currently an internal capability mapping, not proof of installed application identity. It must not be described as production per-app authentication. The Linux RPM installed-application catalog and trusted process-to-package attribution are not complete; do not start an IPC listener or grant protected API access using UID alone, executable paths, or client-declared identities. The authenticated IPC/API path is explicitly outside the ordinary Wayland Clipboard release gate.

## Fedora manual verification sequence

1. Copy text in Wayland application A and paste into independent application B using only `Ctrl+C` and `Ctrl+V`.
2. Repeat in the reverse direction and with a third-party Wayland application.
3. Repeat with multi-MIME content and confirm that the destination receives its preferred advertised representation.
4. Repeat with supported image MIME types and verify byte integrity.
5. Keep a paste active while the source replaces its selection; confirm the old transfer closes or completes consistently and the next paste receives only the new offer.
6. Publish a compositor/provider offer, then replace it with a native client-owned Wayland selection; verify `new_selection` retires the old provider offer, the coalesced provider event does not clear the native selection, and a later stale provider notification cannot republish the retired offer. Then publish a genuinely newer provider offer and confirm that it may become the current compositor-owned selection.
7. Clear a native client selection and verify that no retired provider offer reappears. Repeat with a provider offer replaced by an empty native selection.
8. Disconnect the source during a transfer, then disconnect the destination during a transfer; verify clean recovery and successful subsequent copy/paste.
9. Verify empty selection, unsupported MIME, source that never writes, and session shutdown.
10. Confirm optional history can be disabled or unavailable without changing native copy/paste behaviour.

Record the exact applications/toolkits and MIME types used. A test with two AureaOS-owned components alone is not sufficient evidence of third-party interoperability.

## Release gates

Clipboard must not be described as fully production-ready until:
- focused unit/adversarial tests for native selection lifecycle pass on Fedora;
- protocol and cross-application integration tests pass with at least two independent Wayland clients;
- compositor-thread non-blocking behaviour and cancellation/resource cleanup are verified;
- replacement, clear and both endpoint disconnect cases recover correctly;
- shared keyboard/context-menu Copy/Cut/Paste commands are connected to the focused control and tested end-to-end;
- the shipped implementation and documentation agree that standard copy/paste uses native Wayland data-device transport.

Optional Clipboard History and any protected application IPC API are separate future scopes and must not block or be represented as prerequisites for ordinary copy/paste.

## Test execution and reporting

Run focused tests on Fedora only after the implementation block is ready and the user authorizes verification. Record the exact toolchain, commit, commands, results and skipped tests. Do not treat GitHub CI status as a substitute for Fedora verification. Never claim tests passed unless they were actually executed.


### G. Provider offer publication
- Publish an offer written through `ApplicationClipboard`/`write_for` when the provider snapshot has `owner = Some(ClipboardClientId)`; it must not be mistaken for a native Wayland selection, because native selections are no longer mirrored into the provider.
- Confirm that the published compositor-owned offer is readable only through `send_selection` using the exact requesting Wayland `ClientId`, the current offer generation and the requested MIME type.
- Replace and clear an application-facade offer; verify that stale compositor user data cannot expose a newer payload and that clearing never withdraws a native client-owned selection.
- Keep this API-path verification separate from ordinary native client-to-client `wl_data_device` tests. The Shell IPC listener is not currently started, so source-level bridge correction is not evidence of an active production IPC path.
