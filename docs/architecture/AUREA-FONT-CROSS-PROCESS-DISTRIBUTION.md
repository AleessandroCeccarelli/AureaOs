<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Font and Typography Cross-Process Distribution

- Status: in-process catalog authority, authenticated Shell `FontCatalog1` adapter, shared application-side font client, and the first Shell-owned Appearance typography manager/store are implemented in source. `Appearance1` D-Bus transport, durable wire-level preference operations, private-bus verification, Settings integration and compositor migration remain pending.
- Transport baseline: the existing AureaOS session-bus desktop service.
- Related: `AUREAOS-DBUS-SERVICE-INTERFACES.md`, `AUREA-FONT-SERVICE-CONTRACT.md`, `APPLICATION-APPEARANCE-CONTRACT.md`.

## 1. Current boundary

`TypographySnapshot` and `TypographyProvider` are renderer-neutral in-process contracts. `TypographyController` publishes inside one process. The Shell now has an `AppearanceManager` that loads the user's semantic family preference, resolves it against the current AureaOS catalog and exposes a shared in-process typography provider. Its `TypographyPreferencesStore` persists only `system_default` or a family name using a private atomic configuration file; it never stores font paths or face IDs. An unavailable saved family falls back to the catalog primary family at startup, while an explicit new selection is rejected unless it exists in the current AureaOS catalog. The `org.aureaos.Appearance1` introspection contract includes typed typography fields, but its service and client D-Bus transport remain pending. The current appearance client follows the XDG portal for color scheme and contrast; it does not publish AureaOS typography.

The font catalog is a different data set: grouped family inventory, stable face identities, metadata, immutable font bytes and a catalog generation. A resolved family preference is not a catalog and is not sufficient for Settings or a renderer to enumerate and load faces. Keep these data planes separate.

## 2. Ownership

- **Human Interfaces** owns the system default family and semantic typography roles.
- **Appearance authority** owns persisted user preference, validates family selection against the installed AureaOS catalog and publishes the resolved effective family. The initial Shell `AppearanceManager` and atomic preference store are now implemented in-process; the D-Bus adapter and Settings UI remain pending.
- **Font catalog authority** owns platform discovery, curated/platform merge, the persistent `FontFaceIdRegistry`, immutable catalog generations, refresh and safe face-data access. The initial in-process authority is hosted by the Shell session composition root through `aurea_text_services::FontServices`; this is one shared session owner, not one registry per consumer. The Shell composition root injects `aurea-fontconfig-linux::FontconfigCatalogSource` into the same catalog refresh, using an AureaOS-owned per-user state path for persistent face identities. Fontconfig contributes discovery only; curated manifest entries, stable catalog identities, validation, budgets and publication remain AureaOS-owned.
- **Desktop API** owns transport-neutral contracts; no Fontconfig, FreeType, renderer or D-Bus types escape into it.
- **Applications** consume resolved preference and catalog data; they do not independently choose the global family.
- **Renderer adapters** own shaping, rasterization and local caches, not system catalog policy.

There must be one logical owner of the persistent face-ID registry. Do not instantiate competing registries in Settings, Shell and each application. The initial physical owner is the Shell session runtime: `TextServices` holds one `FontServices` handle backed by one `FontCatalogStore`. This avoids a premature daemon and gives session components one immutable catalog publication point. A later cross-process transport may move the authority only through an explicit lifecycle review; it must not create parallel registries.

## 3. Typography preference transport

The effective AureaOS system family is the default family for every application process, first-party and third-party. Applications do not need to opt in: their toolkit/renderer adapter obtains the initial resolved typography snapshot during startup and follows subsequent generations. An application-specific family selection is an explicit local override; it affects only that application and must never mutate the user's global preference. If the application has no explicit override, it follows the system family again.

The default applies to ordinary application text and UI text. Semantic roles may retain their own metrics and purpose (for example, Terminal's cell grid and monospace role), but the chosen family must be resolved from the system catalog. A renderer may select the appropriate face/weight/style within that family; it may not silently replace the family with a private bundled default. When a role genuinely requires a distinct family, the application must declare that as an explicit role-level choice and keep it local.


Extend the existing `org.aureaos.Appearance1` snapshot instead of creating a parallel preference service. Its typed typography section maps the fields of `TypographySnapshot`:

- preference kind: system default or explicit family;
- canonical resolved family name;
- monotonically increasing typography generation.

A family preference is a name, never a path, URI, Fontconfig pattern or app-local alias. The authority validates explicit selections against the complete current catalog before publishing. If a selected family disappears, it publishes a valid Human Interfaces fallback while retaining the distinction between the user's stored request and the effective family for Settings recovery.

Clients subscribe and obtain the initial snapshot without a lost-update window. They detect service-owner changes, reconnect and refresh. Generation comparisons prevent stale signals overwriting newer state. The D-Bus adapter translates wire snapshots into the existing in-process `TypographyProvider`; applications need not know D-Bus signatures.

## 4. Separate catalog transport

The shared Rust application contract is now present at `aurea_desktop_api::fonts`. `FontServices` implements it directly over the session's single `FontCatalogStore`: face pages are bounded to 64 records, every request is generation-checked, `OpenFace` returns immutable shared bytes with the collection index, and subscribers receive the initial generation plus later invalidations. The catalog store publishes invalidations only after an entire immutable generation is swapped in; subscription registration is synchronized with publication to avoid losing the first update. In-process subscriptions use one-slot bounded queues and coalesce refresh bursts: consumers always reload the latest immutable snapshot, so invalidations are wake-up hints rather than a replayable change log. Type mapping occurs synchronously at publication, without one bridge thread per subscriber. The store caps registered subscriptions at 256; a further registration fails with `ResourceLimit`. Disconnected receivers are reclaimed on the next publication, while the hard cap prevents stale registrations from growing without bound between publications. This is an in-process provider contract, not yet a third-party cross-process endpoint.


Expose a versioned `org.aureaos.FontCatalog1` interface on the existing `org.aureaos.Desktop1` bus name and object path. It has three conceptual operations.

### 4.1 Bounded inventory pages

A page request specifies a catalog generation, opaque continuation cursor and bounded page size. The checked-in `ListFaces` method returns at most 64 flattened face records per page; each carries stable face ID, family name, style name, normalized style, weight, curated emoji presentation role, collection index, validated variation axes and optional public provenance metadata. The wire signature includes weight, emoji role and face index (`a(tssquuua(siii)ss)`) so no face identity or rendering role information is lost. Emoji role is encoded as 0=unspecified, 1=monochrome, 2=color; style is encoded as 0=normal, 1=italic or 2=oblique. Settings groups these records by family locally. The wire record omits `source_id` and all filesystem paths.

The checked-in signature returns flattened face records, at most 64 per page. It deliberately omits `source_id` and all filesystem paths. The service must reject page sizes outside 1–64 and enforce response-size, cursor-length, string-length and descriptor quotas. Cursors are scoped to a generation and session. A stale generation returns a typed error; the client restarts enumeration. A page never mixes generations.

### 4.2 Immutable face data

Do not return font bytes in ordinary D-Bus byte arrays. The preferred Linux transport is a read-only Unix FD passed over the authenticated session bus. The operation returns a sealed immutable memory-backed descriptor plus generation, face ID, byte length and collection face index. The descriptor contains validated font bytes, not the original source path.

On Linux, use a sealed memfd with write, grow and shrink seals applied before transfer. Enforce existing per-face and aggregate resource budgets before exposing data. If immutability cannot be guaranteed, fail explicitly; do not fall back to a writable descriptor or path. The receiver checks length and face index with its bounded parser and limits retained descriptors.

The checked-in `OpenFace` method returns a D-Bus Unix FD (`h`), byte length and collection index. The Shell `FontCatalogBusSession` owns the authenticated `FontCatalog1` endpoint; its interface authenticates unique D-Bus senders against the OS peer identity and applies per-sender list/open quotas. `PrimaryFace` exposes the canonical UI face without asking applications to infer it from sort order. The shared `aurea-font-client` implements the provider contract, including generation-bound primary-face lookup and bounded immutable `FontCatalogSnapshot` construction. The wire metadata also carries the curated emoji presentation role so renderer fallback preserves color-versus-monochrome policy. The shared `aurea-font-client` crate implements `FontCatalogProvider` for applications: it validates bounded pages and metadata, receives the Unix FD, independently enforces a 32 MiB read limit, checks `O_RDONLY` plus all four required memfd seals (`F_SEAL_WRITE`, `F_SEAL_GROW`, `F_SEAL_SHRINK`, `F_SEAL_SEAL`), reads exactly the advertised byte length, and returns immutable face bytes with the collection index. Its `FontCatalogSnapshot` builder pins the primary-face lookup and all pages to one generation, caps enumeration at 512 faces, and preserves emoji presentation roles. Its invalidation listener installs the signal match before fetching the initial generation and coalesces updates into a one-slot queue. Both session-bus and explicit-address connection constructors are provided; applications should share one client instance across their font consumers. Shell now has a private Linux memfd preparation primitive that copies a bounded payload, applies and verifies `F_SEAL_WRITE`, `F_SEAL_GROW`, `F_SEAL_SHRINK` and `F_SEAL_SEAL`, and returns an owned descriptor. Its focused tests cover readback and rejected writes. Shell now also contains a prepared-descriptor cache with a 64 MiB retained-byte budget, a 64-entry cap, least-recently-used eviction, generation-based invalidation and per-request descriptor cloning. Focused unit coverage is checked in for descriptor readback, replacement accounting, LRU eviction and generation cleanup. Shell now also contains a single bounded background preparation worker. Its queue holds at most 32 face requests; identical in-flight generation/face requests share one preparation and allow at most 32 waiters. The worker opens font data through the existing `FontCatalogProvider`, creates the sealed memfd off the D-Bus/render path, applies and verifies all four required seals, reopens it through `/proc/self/fd` as `O_RDONLY`, and inserts only that read-only descriptor into the bounded cache. Requests for stale generations are rejected, and shutdown stops queued work before joining the worker. The worker is now owned by the session's `FontCatalogMonitor`. It starts against the currently published generation, and every successful catalog refresh advances its active generation and invalidates older prepared descriptors. `ShellRuntime` exposes the session-owned preparer to `FontCatalog1`. The D-Bus interface authenticates each unique sender through the OS-backed caller resolver, applies bounded per-sender list/open quotas, and returns only a cloned read-only sealed descriptor. Catalog generation invalidations are forwarded by a stoppable signal worker. Focused worker, cache, memfd and quota tests are checked in but have not been executed. The shared client adapter is now implemented, including generation-bound `PrimaryFace`, bounded metadata validation, sealed-FD verification and a reconnecting invalidation listener. `FontCatalogWatch` owns one listener per client, retries transient snapshot failures, and atomically publishes complete immutable replacement snapshots; existing renderers can retain their previous `Arc` until a safe frame boundary. Private-bus wire verification and first-party application migration remain pending. The preparer is now initialized directly from the curated catalog even when optional Fontconfig discovery cannot start, so the repository-owned font inventory remains available to the service.

### 4.3 Invalidation

A catalog-changed signal carries only the new generation and a bounded change kind. It does not carry the full catalog or font bytes. Clients fetch a coherent new generation and invalidate affected shaping, metrics and glyph caches. After reconnect, generation comparison detects missed signals.

### 4.4 Desktop bus-name ownership

The current runtime has one owner for `org.aureaos.Desktop1`: the Shell's
`FontCatalogBusSession`, which registers `FontCatalog1` at the shared desktop
object path. The new in-process `AppearanceManager` does not claim a bus name.
Do not start another independent connection with the same name when adding
Appearance, menus or other Desktop1 interfaces. The next transport step must
consolidate registration into one Shell-owned desktop bus session composition
root that serves multiple interface objects on the same connection. Keep each
interface implementation, authorization policy and quota manager in its own
domain module; only name ownership and connection lifecycle are shared.

## 5. Consistency and failure behavior

- Published generations are immutable; pages and face handles remain tied to their requested generation.
- Discovery and validation happen off the publication lock. Publish only a complete catalog.
- Failed refresh leaves the previous generation available.
- Stable face IDs survive refresh and restart through the catalog authority's persistent registry.
- Stale face ID/generation pairs are rejected; clients reacquire metadata instead of guessing.
- Restart invalidates transient cursors and descriptors. Clients reconnect and reopen required faces.
- Use the existing typed errors: `IncompatibleVersion`, `InvalidRequest` and `NotAvailable`.

No filesystem scan, OpenType parsing, memfd preparation or blocking discovery runs in a D-Bus handler, render callback or frame-critical path. Handlers serve already-published immutable state and enforce quotas.

## 6. Security and privacy

Authenticate the sender through the trusted bus/OS identity chain; never trust a caller-supplied application ID. Apply per-connection request and FD quotas. Do not expose host paths, home-directory structure or Fontconfig configuration. Validate generation, cursor, face ID, lengths and collection index before allocation or response. Treat all font files as untrusted input even when discovered by Fontconfig. Only the Settings authority may change global preference.

## 7. Application integration sequence

1. Obtain a coherent typography snapshot.
2. Read the current catalog generation and resolve the selected family to stable face IDs.
3. Open required face data through the bounded FD operation.
4. Initialize renderer-local shaping and glyph caches.
5. Subscribe to preference and catalog invalidations.
6. Apply family changes atomically at a frame boundary and invalidate dependent caches.

A temporarily disconnected client may continue using its last valid immutable snapshot and already-open face data, but marks its catalog stale and cannot claim a new selection has resolved. A terminal may keep a monospace semantic grid role, but cannot silently substitute an unrelated private family when the system-selected family is proportional; it must preserve cell geometry through its own layout policy.

## 8. Implementation gates

1. Review shared typography and face metadata types; add only missing transport-neutral values.
2. Introspection XML is checked in for Appearance1 typography fields and FontCatalog1 bounded methods, signals and Unix-FD semantics. The transport-neutral `aurea_desktop_api::fonts::FontCatalogProvider` is implemented by the session `FontServices`. The Shell service adapter now maps the provider to the checked-in methods, authenticates the header sender, enforces bounded per-sender quotas, maps typed errors and transfers read-only sealed memfds. Wire-level and client-side verification remain pending.
3. Implement D-Bus and Linux FD adapters outside `aurea-font-services`. The Shell service adapter and the shared `aurea-font-client` application adapter are now present; private-bus wire verification, descriptor round-trip checks and reconnect behavior remain to be verified. The D-Bus interface now also exposes `PrimaryFace`, authenticated and quota-limited like catalog enumeration.
4. The initial catalog authority is attached to the Shell session runtime through `TextServices`; curated and Fontconfig-discovered faces are merged through one serialized catalog refresh. The session monitor owns the bounded descriptor preparer and advances its generation with each successful publication. Keep this as the only in-process owner. Do not add a generic singleton or daemon by default.
5. Implement the Settings catalog picker over generation-consistent pages, showing every available family and face.
6. UI Paint now has a provider-backed renderer snapshot path and `TextFace::system` opens faces through `aurea-font-client`; emoji presentation roles are preserved across the wire. Panel Preview, Terminal's proportional chrome and Terminal's monospace/fallback backend now load their production catalog through `FontCatalogSnapshot` from the shared session client. Terminal's `Painter` owns one `FontCatalogWatch`, which in turn shares one `Arc<FontCatalogClient>` between its grid and chrome renderers. During the view poll, Painter checks for a newer complete snapshot and rebuilds both renderers; Terminal then recomputes cell geometry and marks the view dirty before the next frame. Old renderer state is retained if replacement construction fails. The remaining consumer work is Settings integration, automatic invalidation-driven snapshot replacement and migration of any other application-local font loading paths.
7. The Shell session now runs a bounded background inventory poll (2-second interval) with a 450 ms debounce and serializes refreshes through the single catalog authority. The worker re-discovers approved user roots, compares metadata snapshots, retains the last successful baseline on scan failure, and publishes only complete catalog generations. Native filesystem notifications and independent Fontconfig-configuration invalidation are not yet implemented; same-size/same-timestamp replacement detection remains a known limitation.
8. Only after this integration is complete, run a separately authorized build, test, packaging and hardware validation campaign.

## 9. Non-goals

This contract does not create a font daemon, duplicate catalog authority in every application, send font bytes as D-Bus arrays, expose filesystem paths, leak platform types into public APIs, or claim runtime integration is already available. The Linux adapter is now a root workspace member and is injected only by the Shell platform composition root. The new client and UI Paint dependency are recorded in Cargo.lock. No build or test campaign has been run; private-bus wire and hardware validation remain reserved for the agreed Fedora phase.
