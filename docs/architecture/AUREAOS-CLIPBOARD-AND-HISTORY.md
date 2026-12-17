<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Clipboard and History Architecture

## Status

The shared session provider, native Wayland `wl_data_device` path, application-facing API, bounded history capture pipeline and generic Aurea Storage adapter are implemented. The compositor mirrors native Wayland offers into the provider and projects authenticated `ApplicationClipboard`-owned offers back into Smithay's data-device selection without echoing native owners. The Unix IPC protocol, bounded server/client transport and `UnixClipboardApplication` adapter are implemented as components, but the production Shell bootstrap is not composed: there is no production installed-application resolver plus PermissionBrokerService wired to the listener, and first-party application startup does not yet inject the authenticated adapter. Clipboard History remains volatile/session-only and disabled by default; no concrete persistent backend or Shell history settings/panel is ready. The Wayland live path and IPC composition still require build, cross-client and hardware verification. This document distinguishes implemented source from verified runtime behavior.

## Ownership

- **AureaOS Clipboard Service** is the single authority for the current selection, client permissions, transfer lifecycle and history policy.
- **Aurea Shell** owns the session-scoped service lifecycle and trusted settings surface.
- **Aurea Compositor** adapts native Wayland selections and authenticates native clients; it does not own history storage or duplicate clipboard state.
- **Aurea Desktop API** defines technology-independent contracts shared by first-party and third-party applications.
- **Applications** publish MIME-typed offers and consume authorized reads. They must not create private system-wide clipboard services.
- **History storage adapter** persists eligible copied payloads and metadata. It is separate from the live selection provider.

The data path is:

Application / Wayland client → Compositor adapter → Clipboard Service → History policy → Storage adapter

Reads travel back through the same service and authorization boundary. Apps never open the history database or storage files directly.

## Application API and permissions

The application-facing contract is ApplicationClipboard, distinct from the trusted in-process ClipboardProvider.

Capabilities are independent:
- ClipboardWrite: publish a selection.
- ClipboardRead: read the current selection.
- ClipboardHistoryRead: list and read retained history.
- ClipboardHistoryClear: clear retained history.

Declaring a capability does not grant it. The permission broker authenticates the application and authorizes each operation. History access is not implied by current-selection access. Reading history is more privacy-sensitive than writing, and clearing history is a separate operation. First-party applications use the same public contracts as third-party apps.

The API exposes bounded metadata in history listings; payloads are read through bounded streams. It does not expose storage paths, database handles, native Wayland objects or service internals.

## User interaction and consistent behavior

Clipboard is a shared system service. It does not belong to Terminal or to any individual application. Every native application must use the same `ApplicationClipboard` contract; Terminal is an ordinary client and must not create a parallel provider.

The intended behavior for AureaOS native text components is:
1. select text with the primary mouse button and drag;
2. right-click the selection to open the consistent AureaOS context menu, offering Copy and Cut when applicable;
3. right-click the destination to open the context menu, offering Paste when a compatible readable offer exists;
4. Paste reads from the central service and respects permissions, MIME negotiation, transfer limits and stream cancellation.

Selection remains the responsibility of the component that displays the text; content transfer belongs to the Clipboard service. Generic shared text controls classify copied and cut selections as Sensitive because they cannot infer whether arbitrary selected text contains private data; only a trusted application with sufficient data-model context may explicitly publish General content. The Compositor provides the standard Wayland path for compatible applications, but must not arbitrarily intercept or reinterpret the internal gestures of third-party applications. External applications retain their own menus and interaction behavior; AureaOS provides interoperability through `wl_data_device` and supported MIME/selection atoms.

Native applications should share the same context-menu design, while action availability remains contextual: Copy/Cut require a valid selection and Paste requires a compatible readable offer. No action may simulate keystrokes or bypass the central Clipboard service to transfer content.

## History and persistence policy

History is opt-in through a user-visible policy. The policy controls whether history is enabled, whether it survives session/restart, maximum entry count, maximum item size and retention duration. History is disabled by default. The engine requires an explicitly session-only store when persistence is disabled and a durable store when persistence is enabled; it rejects mismatched configurations. The session-only store is a deliberate bounded backend (500 items / 512 MiB), not a fallback when durable storage fails. The service clamps every value to platform limits.

Only content explicitly classified as General is eligible. `ClipboardWriteOffer::new` defaults to Sensitive; an application must opt into General with `new_classified` after applying its own data policy. Sensitive and Ephemeral content must never enter persistent history. MIME capture is allowlisted and unclassified Wayland offers remain Sensitive by default. Uncertain content is excluded (fail closed).

History capture must not block the compositor or graphical event loop. Payload materialization, persistence, retention cleanup and decoding run on bounded workers. The live selection remains usable if history storage is disabled, full or unavailable.

The service must not silently truncate content. Each retained item is bounded by the policy and the platform transfer ceiling. MIME representations are retained only when explicitly selected by the capture policy. Previews are optional, size-limited and derived locally.

## History implementation boundaries

The Clipboard Service now has a dedicated history/ module. policy.rs converts user preferences into bounded effective limits and rejects disabled, sensitive, ephemeral or oversized capture candidates. store.rs defines the backend-neutral transactional persistence contract: recovery, atomic insertion, bounded metadata listing, bounded representation reads, retention deletion, count enforcement and clear. The live provider remains independent from the store.

The capture engine now runs on one dedicated worker behind a bounded queue (four pending offers). It accepts only explicitly supported representations (plain UTF-8 text variants and PNG), retains at most three representations per item, enforces an aggregate per-item byte ceiling, derives a bounded plain-text preview, and applies retention/count cleanup after successful atomic insertion. Source reads use bounded chunk streams and an idle timeout. Queue saturation, source errors and storage failures are isolated from the live clipboard path; there is no unbounded memory fallback. The engine is wired into the in-process provider through an immutable history-snapshot hook. Sources that cannot provide an independent stable snapshot are deliberately excluded. Aurea Terminal provides such a snapshot for its immutable text buffer. The compositor's Wayland adapter also has a deferred-cancellation lease so an authorized snapshot can finish after selection replacement; however, native Wayland offers currently default to Sensitive and are not captured until a trusted per-application classification path is available. A generic `StorageClipboardHistoryStore` now maps history records onto `aurea-storage::StorageArchive`: metadata and each MIME payload are separate records, all records for one item are committed atomically, metadata pagination does not load payload bytes, and clear/retention/count enforcement delete each item's records transactionally. Recovery verifies archive integrity, validates metadata and removes incomplete entries. The adapter is independent of redb and accepts a user-private archive supplied by the platform. A separate `VolatileClipboardHistoryStore` supports an explicit session-only preference and is hard-bounded to 500 items and 512 MiB; it is never substituted automatically when durable storage fails. Shell currently configures an explicitly volatile store with the default history policy disabled. The production session starts the authenticated Unix IPC listener with the Shell permission broker and trusted session/application resolvers. The first-party Terminal is the only separate AureaOS application currently wired to receive the session socket endpoint from the Shell launcher; a universal launcher/capability-injection facility for future applications remains outstanding. Persistent content history remains gated and is not enabled by default.

## Persistence technology decision

Clipboard History will consume the platform-owned Aurea Storage contracts. The selected target backend is redb, behind a private Rust adapter; Clipboard must never depend directly on redb types. This is an architectural selection, not a claim that durable history is already implemented.

Production integration is currently gated: the published redb 5.0.1 release has not yet been approved for AureaOS because an upstream fix concerning validation of custom encoded key/value lengths must first appear in an official release and pass AureaOS review. Until then, no redb dependency is added and the Clipboard history store remains backend-neutral.

The durable backend must provide transactional item insertion, bounded pagination, deletion/clear, retention cleanup, crash-safe recovery and per-user/session isolation. Storage belongs under the user's private application data directory with restrictive permissions. Do not invent encryption or claim at-rest encryption until a supported key-management design is selected. Do not store clipboard payloads in logs, diagnostics, crash reports or telemetry.

See AureaOS Storage Architecture and ADR-0001 — Embedded storage backend for the selection rationale and release gate.

## Lifecycle

1. An authenticated client submits a MIME offer and classification.
2. The service validates the offer, caller grants, MIME set and size limits.
3. The current selection is published independently of history.
4. If history is enabled and policy permits, an isolated worker materializes eligible representations and submits them to the history store.
5. The store applies retention, deduplication policy (if enabled), entry and byte limits.
6. Authorized clients request history metadata or stream one retained representation.
7. A clear request deletes retained items and associated payloads; it does not implicitly change the current selection.

If persistence fails, clipboard copy/paste continues and history reports unavailable/degraded state. The service must not keep an unbounded in-memory fallback.

## Privacy and security

- Never retain credentials, password-manager data, passkeys, private keys, payment card details or content marked sensitive/ephemeral.
- Do not infer that a clipboard read grant authorizes history access.
- Do not let applications enumerate another app's private storage or history records.
- Recheck permissions for every history listing and payload read; revocation cancels active streams.
- Avoid previews for non-text data and sensitive/uncertain content.
- History clearing must remove index metadata and stored payloads; backend-specific secure-erasure guarantees must be documented honestly.
- No AI provider or Aurea Intelligence component receives clipboard history unless a separate user-authorized operation explicitly supplies selected content.

## Implementation sequence

1. Keep the current Wayland selection provider as the single live clipboard authority.
2. Implemented: bounded history capture worker and backend-neutral store interface; integrated stable snapshot capture for Aurea Terminal copies.
3. Implemented: generic `StorageClipboardHistoryStore` adapter over Aurea Storage contracts. Remaining: select/approve the concrete backend under the redb release gate and inject the per-user archive from Shell.
4. Implement trusted per-application classification and registration for native Wayland clients; the deferred-cancellation lease is already present.
5. Extend the existing authenticated IPC + Shell permission-broker bootstrap through a universal trusted application launcher; Terminal is currently the only separate first-party app wired to receive the session endpoint.
6. Add Shell settings for enablement, retention, limits and a clear-history action.
7. Integrate first-party applications through the same public API; publish third-party developer documentation.
8. Validate persistence recovery, revocation, large transfers, multi-app interoperability and sensitive-content exclusion.

The current engine and generic archive adapter are implemented, but they are not yet a running end-user history feature: Shell does not configure a concrete persistent archive, native Wayland offers remain conservatively classified as Sensitive until a trusted per-application classification path exists, and the authenticated Unix IPC components are not yet composed into the production Shell bootstrap or injected into launched applications. The user-facing history settings and panel also remain outstanding.


## Storage infrastructure boundary

Clipboard History is a consumer of Aurea Storage, not an owner of a database engine. Its history domain types and retention rules remain in the Clipboard service; archive lifecycle, transactions, durable record access and backend selection belong to Aurea Storage.

The integration is intentionally staged:
- Clipboard keeps its domain-specific history contract until the service adapter is migrated.
- The storage workspace crate exposes backend-neutral archive and transaction contracts only.
- No Clipboard module may import redb or depend on a concrete storage backend.
- The eventual adapter maps one complete clipboard history item to one atomic storage transaction.
- History payloads remain subject to Clipboard's privacy, MIME allowlist, size limits and retention policy; generic storage does not weaken those rules.
- The live Wayland selection remains independent from durable history and must continue to work if persistent storage is unavailable.


## Verification plan

The detailed data-lifecycle, security, integrity, loss/recovery, MIME and paste test matrix is maintained in [Clipboard Verification and Data-Lifecycle Test Plan](../testing/CLIPBOARD-VERIFICATION-PLAN.md). The plan distinguishes implemented tests from release gates that still require Fedora execution and end-to-end integration.
