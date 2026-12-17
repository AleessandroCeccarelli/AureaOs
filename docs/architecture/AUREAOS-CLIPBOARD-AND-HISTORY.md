<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Clipboard and History Architecture

## Status

The AureaOS-owned session Clipboard provider is composed once by Shell and the same provider instance is shared with ShellRuntime and the Compositor. The standard Wayland `wl_data_device` path remains Smithay's native selection transport for ordinary application-to-application copy/paste. The shared provider observes native offers for optional history and first-party typed API access; API-created offers are published back through Smithay. Authenticated application IPC is an optional typed service interface, not a prerequisite or replacement for ordinary Wayland clipboard transfers. Shell starts the per-session authenticated IPC listener with the permission broker and trusted session/application resolvers. The first-party Terminal is currently wired to the typed IPC adapter; ordinary copy/paste for native Wayland and Flatpak Wayland applications uses the standard Wayland path through the same provider. The bounded history capture pipeline and generic Aurea Storage adapter are implemented, but durable content history remains gated and disabled by default; the live selection path is independent of history. Source-level integration is not a claim of successful build, CI, cross-client runtime or hardware verification.

## Ownership

- **AureaOS Clipboard Service** is the single authority for AureaOS typed clipboard operations, client permissions, transfer lifecycle and history policy. Smithay owns the live native Wayland selection protocol state.
- **Aurea Shell** owns the session-scoped service lifecycle and trusted settings surface.
- **Aurea Compositor** delegates ordinary native Wayland selection and receive operations to Smithay, observes selections for optional history/API access, and publishes API-owned offers back into the standard data-device path; it does not own history storage.
- **Aurea Desktop API** defines technology-independent contracts shared by first-party and third-party applications.
- **Applications** publish MIME-typed offers and consume authorized reads. They must not create private system-wide clipboard services.
- **History storage adapter** persists eligible copied payloads and metadata. It is separate from the live selection provider.

## Non-negotiable ownership rule: Clipboard belongs to AureaOS

**Clipboard is owned by AureaOS. Every application, including every first-party native application, is only a producer or consumer of clipboard data.** There is one authoritative Clipboard service per desktop session. No application may own a private system-wide clipboard provider, maintain a competing current-selection state, or transfer copied payloads directly to another application.

The Shell creates one `ClipboardService` for the session and shares the same instance with ShellRuntime and the Compositor. The Compositor adapts application protocols to that provider; it must not create another authority or a second copy of the current selection. Application APIs describe how apps request publication and reads; they do not transfer service ownership to apps.

The required user-visible sequence is:

`APP A — Copy text/image → AUREAOS CLIPBOARD → APP B — Paste text/image`

```mermaid
sequenceDiagram
    participant A as App A (source)
    participant W as Compositor / Wayland adapter
    participant C as AureaOS Clipboard Service
    participant B as App B (destination)

    A->>W: Copy: MIME offer + read source
    W->>C: Register client and publish offer
    C->>C: Validate identity, grants, MIME and limits
    C-->>W: Confirm current offer and generation
    Note over C: One authoritative selection per session
    B->>W: Paste: request available formats
    W->>C: Read request for compatible MIME
    C->>C: Authorize destination and validate generation
    C-->>B: Bounded stream of requested representation
    B->>B: Decode and insert into its document
```

The typed IPC adapter for first-party AureaOS applications reaches this same central service; it does not introduce a second owner or direct App A-to-App B transfer.



### Copy: source application to the system

1. The user selects text or an image in App A and chooses Copy or Cut.
2. App A keeps ownership of its selection and publishes an offer containing the MIME representations it can actually provide. UTF-8 text may use `text/plain;charset=utf-8`; an image may use a supported image MIME type such as `image/png`. Never advertise a format that cannot be streamed.
3. The offer enters the one system Clipboard provider through the supported platform adapter. Native Wayland apps use `wl_data_device`; first-party AureaOS apps may also use the typed `ApplicationClipboard` facade where needed.
4. Clipboard validates the source identity, write authorization, MIME metadata, limits and offer lifecycle. It creates a new generation-aware offer and retains the authorized read source. The live provider may stream from that source on demand; it must not require an app-to-app direct connection or an unbounded full-payload memory copy.
5. The offer becomes the current system selection. If history is enabled and the classification allows it, a separate bounded worker may capture eligible representations asynchronously.
6. For Cut, App A removes the selected content only after publication succeeds. Clipboard never edits App A's document.

### Paste: system to destination application

1. The user focuses App B and chooses Paste.
2. App B requests the current offer and chooses a representation compatible with its destination control. It does not contact App A or consult a private cache.
3. Clipboard checks the receiving client's read authorization and validates that the offer and requested MIME representation are still current.
4. Clipboard streams the requested representation to App B in bounded chunks with backpressure, timeouts and cancellation. The transfer must not block a graphical event loop.
5. App B decodes and inserts the received data into its own document/control. Clipboard never edits App B's document.

If no MIME type is shared, the source is gone, the offer has been replaced/cleared, or authorization is denied/revoked, Paste fails safely. Stale offer generations must never be read.

### One authority, multiple protocol adapters

- **Native Wayland and Flatpak Wayland apps:** use the standard `wl_data_device` protocol. The Compositor maps source and destination clients to session-scoped Clipboard identities and routes both directions through the same `ClipboardService`. Basic copy/paste does not require the private AureaOS socket or a dedicated clipboard portal.
- **First-party AureaOS application services:** may use `ApplicationContext::clipboard()` and `ApplicationClipboard` for typed access and AureaOS-specific operations such as permission-scoped history. The authenticated Unix IPC adapter wraps the same central provider; it is not another owner.
- **Shell and Compositor:** use trusted internal interfaces for session lifecycle, offers, client registration, permissions and Wayland integration. Neither duplicates the authoritative selection state.
- **X11/XWayland apps:** are not automatically supported by the Wayland path; compatibility must be separately implemented and verified.

### Responsibility boundary

Clipboard owns the current system offer, offer generations, MIME metadata, client registration, authorization, stream lifecycle, transfer limits, cancellation and history policy. It may retain a stable reference to the source and stream the payload on demand.

Clipboard does not own the application's text selection, source document, destination document, focus or rendering. Those remain the responsibility of the application and its Human Interfaces controls. Clipboard does not decide when a Cut operation deletes source text and does not simulate keyboard shortcuts.

History is a separate optional feature, not the live Clipboard and not a prerequisite for Copy/Paste. It is disabled by default; Sensitive and Ephemeral content must not be retained. History-storage failure must never interrupt the ordinary live copy/paste path.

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

The capture engine now runs on one dedicated worker behind a bounded queue (four pending offers). It accepts only explicitly supported representations (plain UTF-8 text variants and PNG), retains at most three representations per item, enforces an aggregate per-item byte ceiling, derives a bounded plain-text preview, and applies retention/count cleanup after successful atomic insertion. Source reads use bounded chunk streams and an idle timeout. Queue saturation, source errors and storage failures are isolated from the live clipboard path; there is no unbounded memory fallback. The engine is wired into the in-process provider through an immutable history-snapshot hook. Sources that cannot provide an independent stable snapshot are deliberately excluded. Aurea Terminal provides such a snapshot for its immutable text buffer. The compositor's Wayland adapter also has a deferred-cancellation lease so an authorized snapshot can finish after selection replacement; however, native Wayland offers currently default to Sensitive and are not captured until a trusted per-application classification path is available. A generic `StorageClipboardHistoryStore` now maps history records onto `aurea-storage::StorageArchive`: metadata and each MIME payload are separate records, all records for one item are committed atomically, metadata pagination does not load payload bytes, and clear/retention/count enforcement delete each item's records transactionally. Recovery verifies archive integrity, validates metadata and removes incomplete entries. The adapter is independent of redb and accepts a user-private archive supplied by the platform. A separate `VolatileClipboardHistoryStore` supports an explicit session-only preference and is hard-bounded to 500 items and 512 MiB; it is never substituted automatically when durable storage fails. Shell currently configures an explicitly volatile store with the default history policy disabled. The production session starts the authenticated Unix IPC listener with the Shell permission broker and trusted session/application resolvers. The first-party Terminal is currently the only separate AureaOS application wired to the typed IPC adapter. Its shared SDK helper resolves the fixed session endpoint beneath the OS-provided `XDG_RUNTIME_DIR`; application code does not choose or construct the socket path. A universal launcher/capability-injection facility for future first-party application contexts remains outstanding. Persistent content history remains gated and is not enabled by default.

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

1. Preserve the one Shell-owned `ClipboardService` as the sole authority shared by ShellRuntime and Compositor.
2. Keep the standard Wayland `wl_data_device` adapter as the universal basic copy/paste route for supported native and Flatpak Wayland apps.
3. Keep the authenticated `ApplicationClipboard` IPC adapter as an optional typed interface to the same provider, never as a parallel owner.
4. Complete first-party application integration through shared Human Interfaces controls and the trusted application context/launcher; Terminal is the current typed-IPC consumer.
5. Complete trusted content classification for history capture; native Wayland offers without trusted classification remain Sensitive and excluded.
6. Approve and inject the durable per-user history archive only after the redb release gate.
7. Verify text and image copy/paste between independent native and Flatpak Wayland applications, including MIME negotiation, large transfers, cancellation, revocation and application exit.
8. Run the locked build, CI, Fedora session integration and hardware release gates before marking Clipboard complete.

The live Clipboard provider is composed into the production Shell session and shared with the Compositor; the authenticated IPC server is also started by Shell. The ordinary Wayland data-device path is the universal basic copy/paste transport, while Terminal is the current first-party consumer of the typed IPC adapter. This does not yet prove successful runtime interoperability: build, CI, Fedora cross-client session and hardware checks remain release gates. Durable content history is not enabled; the history capture engine and generic storage adapter exist, but native Wayland offers remain Sensitive until trusted classification is available and the durable backend remains behind the redb approval gate.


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
