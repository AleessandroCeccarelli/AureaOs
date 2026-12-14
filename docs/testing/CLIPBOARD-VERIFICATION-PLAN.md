<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Clipboard — Verification and Data-Lifecycle Test Plan

## Purpose

This plan defines the security, correctness, privacy and resilience evidence required before Clipboard is considered production-ready. It follows each datum from the producing application to the receiving application and, where explicitly permitted, through history storage.

A passing unit test is necessary but not sufficient. Protocol interoperability, desktop integration and hardware/session behaviour must also be verified on Fedora.

## Data lifecycle and trust boundaries

1. **Acquire:** an application or Wayland client advertises MIME representations and provides their bytes through a bounded stream.
2. **Authenticate and authorize:** the service resolves the caller identity and checks the relevant capability. Read, write, history-read and history-clear are separate permissions.
3. **Validate:** reject malformed MIME identifiers, unsupported representations, invalid source leases, oversized chunks, empty/invalid streams and stale offer identifiers. Never silently truncate.
4. **Publish:** the live offer becomes the single authoritative selection. History capture is an independent best-effort operation and must not block or break copy/paste.
5. **Classify:** only explicitly trusted `General` content may be considered for history. `Sensitive`, `Ephemeral`, unknown and unclassified native Wayland offers fail closed.
6. **Capture and retain:** a bounded worker reads an immutable source snapshot, applies MIME and byte policies, and submits an atomic history record.
7. **Read and paste:** the recipient requests a specific MIME representation. The service rechecks authorization, streams bounded chunks and reports a terminal success or failure.
8. **Replace, revoke, clear or exit:** stale streams are cancelled; old source leases are released; clear invalidates in-flight history captures; session-only data is discarded at session end.

## Required test suites

### A. Acquisition and validation
- Valid UTF-8 text, plain text variants, PNG and supported MIME negotiation.
- Multiple advertised MIME types; selection of the requested representation.
- Invalid MIME syntax, duplicate/unsupported MIME types and malformed offers.
- Empty payload, zero-length chunks, oversized chunks and aggregate payload over policy limit.
- Source disappears, becomes invalid, panics, blocks or returns a transport error.
- Offer replacement while a read or history snapshot is in progress.
- Confirm that acquisition does not synchronously block the compositor/event loop.

### B. Data integrity and paste
- Byte-for-byte round trip for text, PNG and GIF on the live selection path.
- Large payloads split into bounded chunks with no missing, duplicated, reordered or silently truncated bytes.
- Correct MIME is delivered to the requesting application; unsupported MIME and stale offer IDs fail explicitly.
- Concurrent readers receive the same immutable offer generation.
- A replacement affects new reads and cancels old-generation reads without corrupting the new offer.
- Recipient disconnect and cancellation terminate the transfer and release resources.
- Integration test: copy in application A, paste in application B; repeat in the reverse direction and across supported first-party/third-party clients.

### C. Classification and sensitive data
- Default offer classification is Sensitive unless a trusted producer explicitly marks it General.
- Sensitive and Ephemeral text, image, GIF, credential-like and unknown content never enters history.
- Native Wayland offers without trusted classification are excluded.
- Password-manager, passkey, private-key and payment-data workflows must be tested with synthetic fixtures only; never put real secrets in test logs or fixtures.
- Binary formats must never create text previews. Text previews are UTF-8 validated, bounded and sanitized.
- AI, diagnostics, telemetry and crash reporting must not receive clipboard contents implicitly.

### D. Authorization and isolation
- Unauthenticated caller, wrong UID/session, forged identity and missing capability are denied.
- ClipboardRead does not imply ClipboardHistoryRead or ClipboardHistoryClear.
- Permission revocation during a transfer cancels that caller's stream promptly.
- One application's revocation/disconnect does not revoke or expose another application's state.
- Applications cannot enumerate another application's private history or access storage paths/database handles.
- IPC framing, peer credentials, message length, concurrent connection and resource limits require dedicated protocol tests before IPC is declared production-ready.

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

## Current implementation boundary (must remain explicit)

The history capture allowlist currently includes plain UTF-8 text variants and `image/png`; it does **not** include `image/gif`. GIF can be transported as a live MIME offer, but the history engine must not retain it until a deliberate policy and resource-limit review approves it. Current PNG capture preserves the offered bytes; it does not yet claim full PNG structural/decoder validation.

The existing test module already covers client lifecycle, permission changes, cancellation, stale offers, bounded streaming, source failure/panic, stable history snapshots, sensitive-content exclusion and persistence-mode mismatch. Additional tests in this change cover byte-for-byte live PNG/GIF paste and the current history boundary (PNG eligible, GIF excluded, Sensitive PNG excluded).

## Release gates

Clipboard must not be described as fully production-ready until:
- all unit and adversarial tests pass locally on Fedora;
- protocol and cross-application integration tests pass with at least two independent clients;
- compositor-thread non-blocking behaviour and cancellation/resource cleanup are verified;
- persistent storage recovery and failure injection are tested against the approved durable backend;
- MIME/image validation and resource-exhaustion limits are implemented for every retained binary format;
- the context-menu Copy/Cut/Paste actions are connected to the focused target and tested end-to-end;
- the documented IPC and permission model matches the actual shipped implementation.

## Test execution and reporting

Run the focused crate tests on Fedora after pulling the branch, then run the relevant workspace checks and hardware/session integration scenarios. Record the exact toolchain, commit, commands, results and any skipped tests. Do not treat GitHub CI status as a substitute for Fedora verification. Never claim tests passed unless they were actually executed.


## Additional tests added on main

Additional coverage now verifies: partial payload followed by source failure ends in a Failed event rather than successful completion; malformed MIME identifiers are rejected; oversized history candidates are dropped without truncation; text context-menu Cut/Copy/Paste enabled states follow focused-control capabilities; folder-background Paste is enabled only for a capable destination; and the shared Ctrl+X/Ctrl+C/Ctrl+V shortcuts remain canonical.

These tests exercise API contracts and menu models. They do not prove that the rendered menu is connected to the live service. Runtime application-menu integration still requires authenticated IPC and dispatch back to the application that owns the focused control. The compositor must not inspect or infer private client content.
