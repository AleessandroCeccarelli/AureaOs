<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Shared Font Service Contract

**Status:** architecture contract for implementation  
**Date:** 10 December 2026  
**Historical authoring branch (10 December 2026):** `feature/aurea-terminal-development`  
**Current project policy:** all work is performed directly on `main`.

## Purpose

AureaOS must use one deterministic font inventory and fallback policy across compositor-owned labels, shell controls and Aurea Terminal. Renderers may have different pixel targets and lifecycles, but they must not independently discover, load or rank the same system fonts.

This contract defines the boundary before a backend is selected. It does not add a font engine or claim that a shared font service is implemented.

## Ownership decision

Create a dedicated `aurea-font-services` crate rather than extending `aurea-text-services`.

- `aurea-font-services` owns font inventory, stable face identity, immutable font data, metadata, matching/fallback decisions and shared resource budgets.
- `aurea-text-services` continues to own text-domain orchestration: insertion, composition, emoji catalog and recents, dictation/read-aloud coordination and shared text preferences.
- `aurea-compositor` owns compositor drawing and its renderer adapter.
- `aurea-terminal-wayland` owns terminal grid geometry, row/cell mapping, text itemization and its renderer adapter.
- A future shared shaping adapter may be introduced only after the backend prototype is accepted. Font inventory must not become coupled to a particular shaper or rasterizer.

The font service must not depend on Wayland protocol objects, client toolkits, GPU APIs, a shell toolkit or renderer-specific pixel types.

## Contract surface

The public surface should remain small and backend-neutral:

- `FontCatalog`: immutable snapshot of every available bundled and platform-installed face and its metadata; exposes both individual faces and a deterministic distinct-family inventory.
- `FontFaceId`: stable identifier within a catalog generation; never a vector index exposed to consumers.
- `FontFaceInfo`: family, style, weight, stretch, supported axes, source identity and coverage summary where available.
- `FontFaceHandle`: cheap, cloneable handle to immutable face bytes/metadata; no raw FreeType face or third-party parser type escapes.
- `FontRequest`: family preference, weight, style, stretch, script/language hints and presentation intent.
- `FallbackRequest`: one complete grapheme cluster plus script/language and emoji/text presentation intent.
- `FallbackResult`: selected face handle and an explicit coverage result; missing coverage is represented, never silently described as success.
- `CatalogGeneration`: invalidates derived face/shape/raster cache entries when inventory changes.
- Typed errors distinguish unavailable catalog, unreadable source, malformed font, unsupported face/index, missing coverage and resource-budget exhaustion.

Exact Rust signatures are intentionally deferred until the first backend prototype clarifies the minimum required metadata. Do not expose `read-fonts`, HarfRust, Skrifa, Swash, Fontique, FreeType or fontdue types in this contract.

## Font discovery and loading

1. The catalog includes every font face shipped from the AureaOS repository manifest and every supported user-installed/system-installed font discovered through the platform font catalog. The current repository inventory contains seven font files across five families; none may be omitted from the future Settings → Fonts inventory.
2. The repository manifest defines deterministic metadata, stable identity, face/style information and licensing/provenance for bundled assets. Platform discovery adds installed families without replacing or hiding repository-managed entries.
3. Discovery is explicit, bounded, performed off the frame path and generation-tracked. Do not recursively scan arbitrary user/system paths on every renderer startup; use the supported system font catalog for installed-font enumeration.
   Platform sources stream discovered faces through the catalog visitor; they must not first allocate an unbounded vector. The shared builder validates each face as it arrives, enforces face/byte ceilings immediately and commits the source ingestion only when the complete enumeration succeeds.
4. Read each font source once per catalog generation. Validate file size and face index before parsing; retain immutable bytes behind shared ownership.
5. A source identity is the stable identity of the underlying font file, paired with its collection face index. The same `(source_id, face_index)` must occur at most once in a catalog, even if an adapter proposes different `FontFaceId` values or family aliases. A collection file may contribute multiple faces only when their face indices differ. Source IDs must be stable across refreshes and must not be derived from an in-memory vector position.
6. A malformed optional face is quarantined and reported. It must not prevent the desktop or Terminal from starting if a valid primary face remains.
7. A missing or malformed primary face produces a typed service error. Callers choose a documented safe fallback; they must not panic or repeatedly retry filesystem I/O in a frame loop.
8. Face handles are immutable and may be shared across workers. Mutable rasterizer state and thread-affine native handles remain private to renderer workers.

## Matching and fallback

- Match by explicit request attributes first, then deterministic manifest priority.
- Resolve fallback for a complete extended grapheme cluster, not individual Unicode scalar values. Combining marks, variation selectors, keycaps, regional-indicator pairs, modifiers and ZWJ sequences must remain intact.
- Use script and language hints to rank candidates, but verify actual glyph coverage for the whole cluster before selecting a face.
- Emoji/text presentation is an explicit hint. VS15 requests text presentation; VS16 requests emoji presentation where the font supports it. Curated face metadata declares semantic emoji capability (unspecified, monochrome or color); emoji presentation ranks the AureaOS-owned color face first, while text presentation ranks non-color faces first. Coverage still must be verified for the complete grapheme.
- If no face covers the complete cluster, return a structured missing-coverage result. The renderer may draw the primary face's missing-glyph symbol, but must not split the cluster into unrelated faces without an explicit, tested policy.
- Bidi resolution belongs to the text-layout layer over the complete logical paragraph/terminal row, before visual shaping runs are split by style or font. The font service supplies face selection; it does not reorder terminal cells.

## Resource and cache policy

The service owns budgets and accounting, not an unbounded global cache.

- Bound manifest entries, source-file bytes, open face data, per-face metadata and concurrent loads.
- Cache keys include catalog generation, face ID, variation coordinates and all matching-relevant request attributes.
- Renderer-specific shape/raster cache keys additionally include size, scale, hinting/raster mode, palette and subpixel phase. Those caches remain owned by the renderer adapter.
- Cache insertion must be fallible and budget-aware. On pressure, evict least-recently-used derived entries before rejecting a new face load.
- Use checked arithmetic for byte counts and dimensions. Reject oversized or overflowing inputs before allocation.
- Avoid holding global locks while parsing, shaping or rasterizing. Publish a fully validated immutable face only after loading completes.
- Catalog replacement is atomic from consumers' perspective; old handles remain valid until released.

Initial numeric budgets should be selected from measured AureaOS font assets and realistic multi-window workloads during the prototype, then made explicit constants/configuration. Do not invent arbitrary production limits before measuring the shipped font set.

## Renderer integration

The compositor and Terminal use the same catalog and fallback decisions but retain renderer-specific adapters:

- The compositor can continue to use its existing raster path during migration; its hardcoded `font_set.rs` becomes an adapter consumer only after the shared service is ready.
- Terminal's `TextShaper` contract remains Aurea-owned. Its adapter converts shared face handles to private backend objects and maps glyph IDs, clusters, advances, offsets, bearings and bitmap formats into `ShapedTextRun`.
- A renderer must never construct a font catalog or reread font files for each label, row or frame.
- Pixel size, DPI, output scale and subpixel placement belong to the renderer request/cache key, not to the shared face identity.
- Full-color glyph rendering remains a separate capability from monochrome outline rasterization. Preserve source pixel format and alpha semantics explicitly.

## Failure and threading guarantees

- No panic for malformed fonts, unsupported tables, missing glyphs, failed rasterization or cache exhaustion.
- No filesystem I/O, font scanning, unbounded parsing or synchronous font download in the Wayland event loop or frame callback.
- Expensive discovery/parsing occurs during service initialization or on a bounded worker path; consumers receive a ready catalog snapshot or a typed unavailable result.
- Never share mutable FreeType faces across threads. Native handles are worker-local and dropped on their owning worker.
- A failed optional font load is observable through structured diagnostics but does not crash unrelated text rendering.
- Every public operation has bounded input size and bounded output/allocation behavior.

## Migration sequence

1. Add the crate boundary and backend-neutral catalog/face/fallback contracts; no new shaping/rasterization dependencies.
2. Build the curated catalog from the font manifest and add deterministic matching plus malformed/missing-font handling.
3. Add focused unit tests for stable IDs, catalog generations, whole-grapheme coverage, deterministic fallback, error paths and resource accounting.
4. Adapt compositor text and color-emoji paths to consume shared face data without changing the existing rendering behavior.
5. Prototype HarfRust + Skrifa + Swash behind the Terminal adapter; reconcile their exact dependency graph and MSRV before adding any dependency.
6. Verify Latin, combining marks, CJK, Arabic/Hebrew, emoji sequences, COLR color glyphs, fallback and malformed fonts on actual AureaOS assets.
7. Only then connect the native Terminal window to the shaped frame path and perform one integrated verification pass.

## Explicit non-goals

- Replacing `aurea-text-services` or moving emoji catalog/recents into the font service.
- Making the compositor or Terminal depend on each other's renderer.
- Introducing GTK, Qt, COSMIC Text or another desktop's UI framework.
- Replacing the compositor's current Rustybuzz/FreeType implementation as part of this Terminal block.
- Selecting a production shaper/rasterizer before prototype and compatibility gates pass.
- Adding a font daemon or process boundary without a demonstrated lifecycle or security requirement.

## Current repository facts

Current repository state (30 December 2026): `aurea-font-services` owns the backend-neutral catalog, face identities, immutable face data and fallback contracts. `aurea-text-services` now exposes a `FontServices` facade backed by one `FontCatalogStore`, and the Shell session composition root initializes it from the curated AureaOS manifest. This is the initial in-process catalog authority; it is not a daemon. The Linux Fontconfig adapter exists as a separate platform crate but is not yet attached to the session catalog, so user/system font discovery is not yet available through this authority. Aurea Terminal still loads a curated-only catalog privately and has not yet migrated to the session/cross-process catalog. The compositor renderer and color-emoji path remain renderer-owned adapters; full-color CBDT/CBLC rendering is not claimed.

The inspected HarfRust 0.16.2 release uses `read-fonts ^0.47.0`, requires Rust 1.85 or later and scales shaping metrics manually from font units. This supports a low-level prototype but does not remove the need to set and enforce AureaOS's own workspace MSRV. Keep the current compositor dependency versions unchanged during this work.

## Acceptance

This contract is accepted only when both compositor and Terminal can request the same catalog/fallback result, all resource/error paths are bounded, third-party types remain private, and existing compositor rendering behavior is preserved through migration.


## Implementation progress — first service slice

The workspace now registers `aurea-font-services`. Its initial backend-neutral types include immutable face handles, stable face IDs, catalog generations, family/weight requests and explicit grapheme fallback results. The curated manifest matches the seven font files installed by `tools/iso/fedora/config.sh`: Noto Sans regular/italic variable faces, Noto Sans Symbols 2, Noto Sans Math, Noto Color Emoji and Source Code Pro regular/bold.

The catalog loader reads only manifest paths, requires the primary Noto Sans face, skips absent optional faces, and applies per-file and aggregate byte ceilings. Reads are bounded even if a source changes after metadata inspection. It does not yet parse or validate OpenType tables. Accordingly, fallback currently reports `CoverageStatus::Unverified`; it never claims coverage before a cmap parser is integrated. The parser-backed coverage adapter is the next implementation slice.

Focused unit tests cover catalog construction, duplicate IDs, family/weight matching, explicit unverified fallback and manifest identity/primary-face invariants. They have been authored but not executed. No font-engine dependency has been added, and compositor rendering has not yet been migrated.


## Backend research update — 10 December 2026

A current documentation check has materially updated the Open Tech Foundation Fonts candidate: the live docs.rs pages now identify `otf-fonts-core` and `otf-fonts-shape` as 0.5.0, not only the 0.1.0 release first seen in the initial search. The shape crate documents HarfRust 0.16.2, `read-fonts =0.47.0`, ICU properties/segmenter and `unicode-bidi 0.3.18`. Its documented shaping API accepts a font stack, itemizes mixed text by bidi level/script/font, selects fallback per grapheme, and reports uncovered text. The docs describe conformance comparisons against HarfBuzz and the Unicode 18 bidi corpus. These are upstream documentation claims, not AureaOS test results.

The core API provides `Font::from_bytes(Arc<[u8]>, face_index)`, `glyph_id(char)` and `chars()`; font objects are immutable and documented as Send + Sync. This makes it a credible parser/metadata adapter candidate for the existing immutable face bytes. However, scalar cmap membership alone is not proof that a multi-scalar emoji grapheme is rendered as one valid glyph sequence; sequence correctness must be verified by the shaping layer and explicit missing-cluster reporting.

The live docs currently expose a version discrepancy between search-index snippets (0.1.0) and the version rendered by docs.rs (0.5.0). Do not pin a dependency from search snippets. Resolve the exact crates.io release metadata, Cargo.toml, rust-version and feature/dependency graph at implementation time. The 1.88+ MSRV claim currently appears in the umbrella crate documentation; verify the exact MSRV for the selected individual crates before adopting them.



A newly published candidate changes the shaping comparison and must be evaluated before dependencies are added: the Open Tech Foundation `otf-fonts` stack, currently at 0.1.0. Its `otf-fonts-core` exposes its own `Font` API for names, metrics, cmap/character coverage, outlines, variations and embedding rights. The separate `otf-fonts-shape` crate combines HarfRust with script itemization, Unicode bidi (UAX #9), whole-grapheme font fallback and explicit reporting of clusters no font covers. Its documentation reports comparison against HarfBuzz for several scripts and the Unicode 18 bidi conformance corpus. The umbrella crate currently requires Rust 1.88+ and uses Apache-2.0 licensing. These are upstream claims and require independent AureaOS prototype verification.

This candidate is architecturally interesting because its shape layer explicitly performs bidi and itemization across the full text input before producing logical and visual runs; it directly addresses the previously identified risk of resolving direction independently inside style-split terminal runs. It also exposes a missing-coverage list instead of silently dropping uncovered clusters.

It is not selected for production. Version 0.1.0 is very new; the current public stack is broader than Aurea Terminal needs (paragraph layout, subsetting and WOFF features are not required for the terminal grid); and `otf-fonts-core` provides outlines, not a complete Aurea-owned pixel/color-glyph raster path. We must verify exact feature flags, dependency graph, MSRV, memory bounds, thread-safety, malformed-font behavior, licensing and actual output mapping before adoption. Keep the renderer-owned rasterization and color glyph boundary separate.

The current comparison is therefore:

| Candidate | Strength | Open question |
| --- | --- | --- |
| HarfRust + Skrifa + Swash | Focused shaping, font metadata/paint graph and rasterization components; granular adapters | We own bidi/itemization/fallback integration; dependency versions and COLRv1 raster path must be proven together |
| Open Tech Foundation `otf-fonts-core` + `otf-fonts-shape` | Integrated cmap, matching, script itemization, whole-grapheme fallback and bidi | 0.1.0 maturity, Rust 1.88+ MSRV, API fit and raster/color glyph integration |
| Existing compositor Rustybuzz + FreeType | Already deployed and known to the compositor | Keep isolated during Terminal prototype; do not make it the shared service API |

No dependency is added by this research update. The next code slice introduced the Aurea-owned `FontCoverageProvider` seam. The catalog can now ask a provider to verify an entire grapheme against each deterministic face candidate, distinguishes `Covered`, `Missing` and `Unverified`, and propagates parser/resource errors rather than silently converting them into missing coverage. The conservative no-parser path remains explicitly `Unverified`. Focused tests were added for complete ZWJ-cluster selection, all-faces-missing behavior and empty-cluster rejection; these tests have not been executed. The concrete parser remains undecided until both candidates have been prototyped against the actual seven-font manifest.


## Backend research correction — 10 December 2026

A direct check of the currently published docs.rs crate pages resolves the version discrepancy above: the published Open Tech Foundation crates exposed by the current registry documentation are **0.1.0**, including `otf-fonts`, `otf-fonts-core` and `otf-fonts-shape`. The earlier statement that the live pages identified 0.5.0 was incorrect and is superseded by this correction. Do not select or pin a 0.5.0 release on the basis of that earlier note.

The current 0.1.0 documentation describes `otf-fonts-shape` as using HarfRust 0.16.2, `read-fonts 0.47.0`, ICU properties/segmenter and `unicode-bidi 0.3.18`. Its public API documents mixed-text script/bidi itemization, per-grapheme font fallback and explicit reporting of uncovered text. The umbrella `otf-fonts` documentation states Rust 1.88+; this is a constraint for the stack unless the exact selected leaf-crate manifests establish a narrower supported configuration. The workspace currently has no declared `rust-version`, so AureaOS must establish its own MSRV before adopting this or any candidate. Upstream conformance statements remain claims to verify against AureaOS's own corpus and fonts.

This confirms the candidate remains interesting for whole-row bidi and grapheme fallback, but does not make it production-ready. It is new, its default umbrella features include capabilities the Terminal does not currently need, and the shaping API does not replace Aurea-owned renderer adapters, pixel rasterization, color glyph composition, or the shared catalog contract. No dependency is approved or added by this correction.

### Cache and lifecycle clarification

The service must distinguish three cache layers:

1. **Catalog/face cache — Aurea-owned:** immutable parsed face metadata and parser objects, keyed by catalog generation plus face identity. A face is parsed once per generation, not once per grapheme, cell, row or frame.
2. **Shaping cache — adapter-owned:** shaped runs keyed by text content, direction/script/language, face/variation selection and shaping features. It must be bounded and invalidated when the catalog generation changes.
3. **Raster cache — renderer-owned:** glyph images keyed by face/variation, glyph ID, pixel size, output scale, raster mode, palette and subpixel phase. Renderer-specific pixel buffers never enter the shared font-service API.

Cache misses must not trigger unbounded parsing or filesystem I/O on the Wayland event/frame path. Parsing occurs during bounded service initialization or on a bounded worker; immutable validated results are then published. Avoid holding cache locks while parsing, shaping or rasterizing. Errors and budget exhaustion remain explicit; they must never degrade into a false `Covered` result.

A cmap-only implementation may prove scalar membership, but it cannot prove that a multi-scalar grapheme (including emoji ZWJ, flags, keycaps, modifiers or variation-selector sequences) shapes correctly. Such clusters remain `Unverified` until a shaping-aware provider confirms complete-cluster output and reports missing glyphs. Do not cache an unverified result as confirmed coverage.

### Shared system contract

The catalog is a system-level AureaOS service, not a Terminal feature. The compositor, shell and applications request the same immutable catalog generation and matching/fallback policy. The compositor and Terminal may use different renderer adapters, but they must receive consistent face identity and coverage decisions. Text insertion/composition and emoji catalog/recents remain in `aurea-text-services`; font inventory, face data, matching and fallback remain in `aurea-font-services`. No application may independently rescan the system font directories or silently create a competing font stack.


## Backend research correction — 10 December 2026, current registry snapshot

A fresh check of the live docs.rs pages and the normalized published Cargo manifests supersedes the earlier version notes in this document. The current published pages now resolve to **0.5.0**, released 9 December 2026, for `otf-fonts-core`, `otf-fonts-shape` and the umbrella `otf-fonts`. The 0.1.0 release remains in their version histories; it is not the current page version.

The exact normalized 0.5.0 manifests declare **Rust 1.98.1** for both `otf-fonts-core` and `otf-fonts-shape`; the umbrella crate also declares 1.98.1. The workspace does not yet declare its own `rust-version`, and the project's CI toolchain must be checked against this requirement before any adoption. Treat 1.98.1 as the candidate's declared MSRV, not as a requirement for AureaOS until the workspace toolchain policy is deliberately updated.

The 0.5.0 dependency graph is materially clearer:

- `otf-fonts-core`: `read-fonts =0.47.0`, `skrifa =0.50.0`.
- `otf-fonts-shape`: `harfrust =0.16.2`, `icu_properties ~2.4`, `icu_segmenter =2.4.0`, `otf-fonts-core ^0.5.0`, `read-fonts =0.47.0`, `unicode-bidi =0.3.18`.
- The umbrella `otf-fonts` enables shaping, paragraph layout, complex-script dictionary data, subsetting and WOFF decoding by default. AureaOS should not adopt the umbrella defaults if only core parsing and shaping are required; direct leaf dependencies with explicit features would be more controlled, subject to the MSRV gate.

The 0.5.0 core documentation additionally describes COLRv0/COLRv1 paint callbacks and CPAL palettes, plus PNG bitmap access for sbix and CBDT/CBLC emoji strikes. It explicitly does not read SVG glyphs, monochrome EBDT bitmaps or non-PNG sbix images. This is relevant to the installed Noto Color Emoji font, but actual font-file compatibility and renderer mapping still require a local prototype.

The shaping documentation describes whole-grapheme font fallback, mixed-script itemization, UAX #9 bidi, visual runs and explicit missing-text reporting. Its published page reports comparisons with HarfBuzz and Unicode 18 bidi tests; these are upstream test claims and must not be presented as AureaOS verification.

**Decision remains: candidate only, not selected.** The 0.5.0 release is very recent and declares a high Rust MSRV. The next acceptance gates are: establish AureaOS workspace MSRV/toolchain; inspect the exact 0.5.0 source and feature surface; build a small isolated prototype against the seven installed font assets; compare Latin, Arabic/Hebrew, combining sequences, CJK and emoji; validate Noto Color Emoji CBDT output; and measure memory and malformed-font behavior. No dependency is added until those gates pass.

## Parsed face cache — implementation slice

The backend-neutral service now includes `ParsedFaceCache<P>` and the `FontFaceParser` adapter seam. Cache keys combine `CatalogGeneration` and `FontFaceId`; parsed objects are immutable `Arc` values and remain backend-private. The cache has an explicit entry ceiling, parses outside the mutex, publishes results only after successful parsing, exposes generation-retention cleanup and reports lock poisoning/resource exhaustion as typed errors.

Sequential requests for the same face/generation reuse the parsed object. Concurrent misses may perform duplicate parsing before one immutable result is published; this is intentional to avoid holding a global lock during expensive parser work. Cache capacity is hard-bounded; the caller must retire older generations before loading a new generation when capacity is reached. Existing `Arc` handles remain valid after cache retirement.

Focused tests have been authored for same-generation reuse, generation invalidation, entry-budget enforcement, active-handle lifetime and zero-capacity rejection. They have not yet been executed. The parser implementation and third-party dependency remain deliberately unselected.


The parsed-face cache API now accepts a `FontCatalog` snapshot and a `FontFaceId`, rather than a caller-supplied generation plus arbitrary face handle. This makes cache identity derive from the same immutable catalog that supplied the face and prevents accidental generation/face mismatches at call sites. Missing IDs return `FaceUnavailable` without invoking the parser.


## Parsed-face cache hardening — 10 December 2026

The parsed-face cache now enforces both an entry-count ceiling and a retained-memory ceiling. The parser adapter must report a conservative retained-byte estimate for its immutable parsed object. Accounting uses checked addition before publication; an object that exceeds the budget is not inserted. Generation retirement releases the corresponding cache budget while active `Arc` handles remain valid.

This closes an important gap in a count-only cache: a small number of unusually large parser objects must not bypass the service's memory policy. The estimate is adapter-owned and must include heap allocations retained by the parsed representation; it is not the source font byte count, which is already bounded by catalog loading.

Tests now cover retained-memory rejection and accounting release in addition to entry count, generation identity, cache reuse, missing-face handling and active-handle lifetime. They remain authored but unexecuted.

## Registry metadata verification — 10 December 2026

The current docs.rs release pages and normalized published manifests have now been inspected directly. They resolve to `otf-fonts-core 0.5.0` and `otf-fonts-shape 0.5.0`, both published 9 December 2026. A search-index result still surfaced stale 0.1.0 metadata; the live release page lists 0.5.0 and the earlier releases separately. Prefer the live version page and normalized Cargo manifest over cached search snippets.

The exact normalized manifests declare `rust-version = "1.98.1"` for both selected leaf crates. The core pins `read-fonts =0.47.0` and `skrifa =0.50.0`; the shape crate pins `harfrust =0.16.2`, `icu_segmenter =2.4.0`, `read-fonts =0.47.0`, `unicode-bidi =0.3.18`, uses `icu_properties ~2.4`, and depends on `otf-fonts-core ^0.5.0`. Both crates are Apache-2.0. This supersedes any earlier 1.88+ MSRV estimate: the currently inspected leaf manifests state 1.98.1.

The project's current workflow installs the stable Rust toolchain, but no workspace `rust-version` or pinned toolchain file is present at the inspected paths. Therefore the dependency's declared MSRV is a real compatibility gate; do not add it until AureaOS intentionally sets and verifies its supported compiler baseline. The package is a very recent release, so upstream's published HarfBuzz and Unicode bidi comparisons remain upstream claims, not AureaOS acceptance results.

The core documents Noto Color Emoji's CBDT bitmap support through PNG strikes and COLRv0/v1 paint callbacks, while also documenting unsupported SVG glyphs, monochrome EBDT bitmaps and non-PNG sbix images. The seven-font AureaOS prototype must validate the exact installed Noto Color Emoji file and preserve renderer alpha/color semantics before this backend can be approved.


## Cached grapheme coverage adapter — implementation slice

The catalog-aware coverage contract is now wired to the parsed-face cache. `FontCoverageProvider` receives the immutable `FontCatalog` snapshot and a `FontFaceId`; it no longer accepts a detached face handle that could be paired with the wrong catalog generation. `CachedFontCoverage<P>` resolves that identity through `ParsedFaceCache<P>`, then delegates the complete grapheme string to the backend-neutral `ParsedFontFace` capability.

This keeps parser types private, derives cache generation and face bytes from one catalog snapshot, and avoids reparsing the same face for every fallback query. The adapter exposes generation retirement and bounded-cache accounting without exposing the parsed backend object. Parser errors and cache-budget failures propagate as typed service errors.

The new integration test verifies that repeated ZWJ-cluster coverage requests parse the face once, pass the whole grapheme through the parsed-face capability and reuse the cached object. Existing catalog fallback tests were updated to the catalog-aware provider signature. Tests remain authored but unexecuted; no font parser dependency has been selected.


## Shaping-aware coverage contract — implementation hardening

The parsed-face capability is explicitly named `shape_cluster_coverage` and its contract now requires evidence from the shaped output for the complete extended grapheme. Scalar cmap membership alone is not sufficient for a `Covered` result. A backend that cannot verify cluster-level output must return `Unverified`; this prevents combining sequences, variation selectors, emoji modifiers, flags, keycaps and ZWJ sequences from being incorrectly accepted based on independent scalar lookups.

The cache adapter preserves all three outcomes and propagates backend errors unchanged. Additional focused tests cover an `Unverified` result and a typed backend failure. No concrete shaper is wired in yet: the service contract is now ready for a shaping adapter, but actual coverage remains unverified until a backend is selected and exercised against AureaOS's installed font set.

## Shaper candidate assessment — 10 December 2026

The current registry release of `otf-fonts-shape` is 0.5.0 (9 December 2026). Its normalized manifest declares Rust 1.98.1, pins HarfRust 0.16.2, ICU Properties 2.4, ICU Segmenter 2.4.0, `read-fonts` 0.47.0 and `otf-fonts-core` 0.5.0. It offers an attractive high-level pipeline: bidi and script itemization, whole-grapheme font fallback, shaping with context, and explicit missing-cluster ranges. However, the declared MSRV is not compatible with an unspecified AureaOS compiler baseline. Its upstream conformance claims are not AureaOS validation. Keep it as a reference implementation, not a production dependency.

HarfRust 0.16.2 is a lower-level alternative. Its 26 November 2026 release tracks HarfBuzz 15.2.0 and declares Rust 1.85 or later. It uses `read-fonts` 0.47.0 and documents known conformance gaps and malformed-font errors. HarfRust supplies shaping, not the complete AureaOS font-stack policy: bidi paragraph analysis, script itemization, grapheme-level fallback, cluster-to-terminal-cell mapping, cache ownership and rasterization remain separate responsibilities.

Current decision: do not add either dependency in this slice. Prototype the direct HarfRust adapter first only after establishing the actual AureaOS compiler baseline. Keep the high-level `otf-fonts-shape` implementation as a behavioral reference for fallback and itemization. The prototype acceptance gate must include the exact installed Noto Sans variable, Noto Sans Symbols 2, Noto Sans Math, Noto Color Emoji and Source Code Pro files; combining sequences; variation selectors; regional-indicator flags; keycaps; emoji modifiers and ZWJ sequences; Arabic/Hebrew mixed with Latin; CJK; malformed font input; bounded allocation; and stable glyph-cluster byte ranges. Color emoji painting is a separate capability and must not be inferred from successful monochrome shaping.

No dependency, lockfile change, or production renderer migration is authorized by this assessment.

## Workspace Rust minimum supported version — decision, 10 December 2026

**Decision: AureaOS workspace MSRV is Rust 1.85.0.** All workspace packages inherit this value through `workspace.package.rust-version`.

Rationale:

1. Rust 1.85.0 is the first stable compiler for the Rust 2024 edition, which the workspace packages use. Choosing an earlier compiler would contradict the edition declared by the project.
2. The direct HarfRust 0.16.2 candidate declares Rust 1.85 or later, so this floor preserves the option to prototype the lower-level shaping engine without raising the project's baseline.
3. The higher-level `otf-fonts-shape 0.5.0` declares Rust 1.98.1. It is therefore intentionally excluded from the production dependency set: adopting it would raise the minimum by more than thirteen releases without enough AureaOS-specific evidence to justify that cost.
4. A minimum version is a compatibility promise, not a recommendation to build with an old compiler. Development and release CI continue to use current stable Rust; a separate pinned 1.85.0 job checks the declared floor.
5. The MSRV may be raised only through an explicit architecture decision, after checking every workspace crate and dependency, updating this document and CI together, and recording the concrete benefit.

This is a deliberate compatibility floor, not a claim that every target/dependency combination has already passed on 1.85.0. The pinned MSRV CI job is the acceptance gate. If the current locked dependency graph cannot compile at this floor, fix or pin the incompatible dependency where practical; raise the MSRV only if there is no reasonable compatible alternative. Do not silently let a transitive dependency raise the workspace baseline.

The workspace root defines `workspace.package.rust-version = "1.85"`; each package inherits it using `rust-version.workspace = true`. The current stable CI remains the primary build/test environment, while the MSRV job is a compatibility guard.


## Complete inventory and Settings → Fonts requirement

The seven repository-managed font files are all first-class catalog entries:
Noto Sans variable upright and italic, Source Code Pro regular and bold,
Noto Color Emoji, Noto Sans Symbols 2 and Noto Sans Math. The catalog's
family inventory groups multiple faces under one family name while retaining
the individual face metadata for style/weight selection.

Settings → Fonts must display every valid family in the complete catalog,
including specialized symbol, math and emoji families. A family must not be
hidden merely because it is commonly used for fallback. The system default
remains a separate preference from the full selectable inventory.

Additional font assets committed to the repository must be added to the
manifest and image packaging with their licenses/provenance. User-installed
and system-installed fonts must be enumerated from the platform font catalog
when that integration is available. The picker may select only families
whose font data is present and successfully loadable; it must not treat a
font path as a user preference.

The current implementation now exposes `FontCatalog::families()` and
`FontCatalog::face_count()`. The distinct-family list is deterministic and
includes every family represented by the snapshot. This is catalog API
support, not yet the complete installed-font discovery or Settings UI.


## Family and face selection detail

The catalog exposes a grouped `FontFamilyInfo` inventory. Each family entry
contains its canonical display name and every available `FontFaceInfo`, so a
picker can show family names while a style/weight selector can inspect the
actual installed variants. The family list is not a lossy replacement for face
identity: stable `FontFaceId` values and catalog generation remain available
for cache keys and renderer adapters.

`FontRequest` includes both family and normalized style in addition to weight.
Matching is constrained to the requested family (or the system primary family
when omitted), prefers the requested style, then the closest available weight,
and finally stable face identity for deterministic ties. With no explicit
style, normal faces are preferred. If the requested style is unavailable,
matching falls back predictably to another face in the same family; it never
silently crosses into a different family to satisfy weight.

This selection contract does not imply that every family is equally suitable
for every semantic role. Settings may let the user select any installed
family as the global family; applications still request the weight/style
needed for a role and the catalog resolves the closest available face.


## Variable-font metadata — implementation slice

The backend-neutral face model now includes `FontVariationAxis`. Each axis
preserves its exact four-byte OpenType tag and its minimum, default and
maximum values in signed 16.16 fixed-point representation. The catalog
validates printable tags, ordered ranges and uniqueness of axis tags before
publishing a face.

The curated manifest currently leaves `variation_axes` empty. This is
intentional: the repository's Noto Sans files are identified as variable
faces, but axis tags and ranges must be read from their actual OpenType
variation tables by a validated parser. The catalog must not infer ranges
from a family name or silently assume that every variable font exposes the
same axes. A future parser adapter will populate the metadata from the
loaded face and preserve it in the immutable catalog snapshot.

The model can represent common axes such as `wght`, `wdth`, `slnt`,
`ital` and `opsz` without coupling the public API to a specific font
engine. No axis values are currently advertised to Settings until they have
been discovered and validated from the actual font data. Variation
coordinates must become part of face/shaping cache identity when user
controls for them are introduced.


## Variation-coordinate resolution — implementation slice

The catalog now resolves per-face variation requests without exposing backend
types. Callers provide OpenType four-byte tags and signed 16.16 coordinates.
The service returns a deterministic complete coordinate vector in the face's
declared axis order: unspecified axes receive their declared defaults and
out-of-range values are clamped to the validated minimum/maximum.

Unknown tags and duplicate requests return distinct typed errors. This
prevents an application from sending an unsupported axis to a renderer and
ensures equivalent user settings produce stable variation cache keys.

The operation only works with axis metadata already present in the immutable
catalog. Since the current bundled manifest does not yet populate axis tables,
the current bundled faces do not advertise adjustable axes through this API.
The next implementation step is a concrete, bounded OpenType metadata reader
that discovers actual axis tags and ranges from font bytes and publishes a
new catalog generation. No parser dependency has been added in this slice.


## OpenType variation metadata reader — implementation slice

The shared font service now contains a bounded reader for the SFNT table
directory and the OpenType `fvar` table. It supports standalone SFNT faces
and face-indexed TrueType Collections. It validates table and record bounds,
limits directory entries and axis count, accepts only the supported `fvar`
version, validates printable four-byte axis tags and ordered signed 16.16
ranges, and rejects duplicate axis tags.

`FontCatalog::load_curated` populates each face's variation metadata from
its actual font bytes. A malformed optional face is skipped; malformed
metadata in the required primary face fails catalog initialization. Faces
without an `fvar` table simply expose no variable axes.

This reader deliberately does not attempt to replace the existing HarfRust,
Skrifa or Swash shaping/rasterization adapters. It reads only the metadata
needed by the shared catalog and keeps those renderer dependencies out of
`aurea-font-services`. The reader's unit tests are added but have not been
executed; no build or runtime validation is claimed.


### Additional `fvar` structural validation

The metadata reader now also validates the variation-instance section:
instance count and record size are checked with overflow-safe arithmetic,
each record must contain coordinates for every declared axis, and the
complete instance array must remain inside the `fvar` table. This closes a
malformed-table gap beyond validating the axis records alone.

Additional unit cases cover truncated instance records and duplicate axis
tags. These tests are committed but have not been run.

## Platform inventory ingestion — bounded builder slice

`FontCatalogBuilder` is now the common publication path for bundled and
platform-discovered faces. Platform adapters must provide validated face
metadata and immutable bytes to this builder; they cannot bypass catalog
validation or publish a partially constructed snapshot. Duplicate face IDs,
invalid provenance/variation metadata and multiple primary faces are rejected.

The builder applies provisional defensive ceilings of 64 MiB per face,
192 MiB retained source bytes per snapshot and 512 faces. These are safety
guards for the current implementation, not a final sizing decision: they must
be measured against the complete Fedora system/user font inventory and
representative multi-window workloads before the installed-font integration
is considered complete. A limit breach returns a typed error and does not
publish the rejected face. The bundled loader retains its stricter
manifest-specific handling for optional versus required faces.

This slice does not yet enumerate fontconfig/system or per-user font sources,
assign their stable IDs, or connect them to a live catalog refresh. Those
responsibilities remain with the future platform discovery adapter. No
filesystem-wide scan, fontconfig dependency or Settings UI is introduced
here. A focused test has been authored for the face-count ceiling; it has
not been executed.

## Immutable catalog refresh publication — implementation slice

FontCatalogStore now owns the currently published immutable catalog snapshot behind a short-lived read/write lock. Consumers acquire an Arc snapshot and can continue using it while a newer generation is published. Publication accepts only a strictly newer, fully built catalog; stale or duplicate generations are rejected. Discovery, font parsing and validation must happen before publication, so the write lock protects only the snapshot pointer replacement.

This provides the publication primitive needed by a future Fontconfig inventory watcher and Settings preference updates. It does not itself perform font discovery, monitor directories, persist preferences or communicate across processes. Existing consumers must still be wired to the shared provider and must explicitly refresh their renderer caches when the catalog generation changes.

A focused test covers monotonic generation publication and confirms that existing snapshots remain valid after replacement. It has been authored but not executed.

The store now also exposes a serialized `refresh` operation. It reserves the
next generation under a dedicated refresh gate, releases the catalog pointer
lock while the caller performs discovery and builds the complete snapshot,
then publishes only if the builder returns exactly the reserved generation.
Concurrent refresh requests cannot select the same generation. A failed
discovery/build leaves the old snapshot available, and readers continue to
hold their existing immutable `Arc` snapshots throughout the operation.
Generation overflow and refresh-gate poisoning are reported as typed errors.
This is the lifecycle coordinator for refresh transactions; it does not
schedule refreshes or watch filesystem changes by itself. A future platform
monitor must debounce changes and invoke this operation from a bounded worker.
The new focused tests are committed but have not been executed.

## Platform source ingestion contract — implementation slice

The shared font service now exposes `FontCatalogSource` and
`FontSourceFace`. A source enumerates face descriptors and immutable font
bytes; the service ingests them through the same bounded
`FontCatalogBuilder` used for bundled assets. Stable `FontFaceId` and
`source_id` values are the adapter's responsibility and must remain stable
for the same underlying face across refreshes.

For source faces, the builder reads variation-axis metadata from the actual
SFNT/TTC bytes rather than trusting adapter-supplied axis guesses, then
applies the existing metadata, duplicate-ID, face-count and memory-budget
checks. A source enumeration or face-validation error aborts ingestion; the
caller must discard that builder and must not publish a partial catalog.
Only a completely built, validated snapshot may reach `FontCatalogStore`.

This is the ingestion boundary, not a Fontconfig implementation. No system
font enumeration, per-user directory discovery, file watching, stable-ID
allocator or Settings UI is claimed yet. The next slice is the Linux platform
adapter that enumerates Fontconfig-visible files and face indices, validates
source identity and reads each file within the shared resource budgets.

Source ingestion is transactional. The builder stages the complete source against
a copy of its current face map and accounting state, then replaces its state only
when every face has passed OpenType metadata parsing and catalog validation.
Enumeration or validation failure leaves the existing builder unchanged; a
partially ingested source cannot accidentally enter a published snapshot.


## Linux Fontconfig adapter — API assessment, 30 December 2026

**Candidate selected for a bounded prototype: fontconfig 0.11.0 from YesLogic.** This is the current stable release inspected for this decision; the 0.12.0 release candidate is not selected. The crate wraps the host Fontconfig library and deliberately does not silently build a vendored Fontconfig replacement. The Fedora image already treats Fontconfig as part of the native font stack, so the adapter must use that platform service rather than introduce a second font-discovery implementation.

The inspected 0.11.0 API provides the required enumeration path:

- Initialize Fontconfig and create a Pattern.
- Create an ObjectSet containing at least FC_FAMILY, FC_FILE, FC_INDEX, FC_STYLE, FC_WEIGHT, FC_FULLNAME, FC_POSTSCRIPT_NAME and FC_FONTFORMAT.
- Call list_fonts(&pattern, Some(&objects)) and iterate the returned FontSet.
- Read family/style and other properties from each returned pattern; filename() and face_index() expose the source file and collection face index.
- Treat every property read as fallible. Missing or malformed optional metadata must be quarantined or normalized conservatively, never converted into a fabricated family or face.

The high-level Font type alone is insufficient for AureaOS because it only exposes name, path and optional index. The adapter therefore needs list_fonts with an explicit object set. Fontconfig supplies discovery and matching metadata; the shared bounded OpenType reader remains authoritative for fvar axes, and the font bytes remain subject to the catalog's own parsing and budgets.

### Adapter safety and identity rules

1. Enumerate on a bounded worker during catalog refresh, never in a render/frame callback.
2. Do not trust Fontconfig's path or metadata as proof that a font file is safe. Open the reported file, enforce per-file and aggregate limits before retaining bytes, and reject non-regular files or paths that cannot be opened safely.
3. Group faces by canonical source file identity and Fontconfig face index. A collection may legitimately expose several indices for one file.
4. Derive a stable source_id from the normalized source identity, not from a vector position, display name or process-randomized hash. Detect identity collisions and reject ambiguous duplicates.
5. The adapter must supply a stable FontFaceId mapping across refreshes. Do not use DefaultHasher as a persistence format. The exact persistent ID allocator remains an implementation gate.
6. Merge the seven repository-managed manifest faces with Fontconfig-visible faces by source identity plus face index. Do not duplicate a bundled face merely because Fontconfig also discovers it; preserve manifest licensing/provenance when the same file is present in both sources.
7. Do not designate a platform face as the system primary merely because it appears first in Fontconfig enumeration. AureaOS Human Interfaces owns the global default-family policy.
8. Keep the platform dependency outside aurea-font-services. The shared crate remains backend-neutral; a Linux adapter translates Fontconfig patterns into FontSourceFace values and submits them through the transactional streaming builder.

### Dependency and lockfile gate

The crate's native dependency and its exact normalized manifest must be reviewed for MSRV, license, feature flags and transitive native linkage before adding it to a workspace manifest. The dependency must be pinned to the reviewed stable release, and Cargo.lock must be regenerated by Cargo on Fedora; it must never be edited by hand. Until that lockfile update is available, this decision records the adapter boundary and API only: it does not claim that a Linux adapter or Fontconfig dependency has been committed.

The 0.11.0 documentation confirms the high-level API and native-library requirement. It does not by itself establish AureaOS's compatibility, runtime behavior, inventory size or security acceptance. Those remain explicit later verification tasks. No build, test, CI, ISO or hardware validation is claimed.


## Platform face identity registry — implementation slice

The shared face model now exposes FontFaceSourceKey (canonical source ID plus collection face index) and FontFaceIdRegistry. The registry assigns platform-discovered faces from a reserved upper-half ID range, leaving the curated manifest's existing low-numbered IDs unchanged. It uses a monotonic allocator and ordered maps rather than enumeration order, display names or randomized hashers. Re-resolving the same source key returns the same ID; different face indices in one collection remain distinct.

The registry is deliberately an in-memory service-owned primitive. Cloning and retaining the registry across catalog refreshes preserves IDs when Fontconfig enumeration order changes. It does not yet claim stability across process restarts: that requires a durable, versioned key-to-ID mapping owned by the font service. Until persistence is implemented, a platform adapter must not advertise these IDs as restart-stable identifiers to applications or persist them in user preferences. The source key must be canonicalized before it reaches the registry.

Focused tests cover repeat resolution, changed enumeration order, distinct collection indices and rejection of empty source identities. They are committed but have not been executed.


## Persistent platform face identity — implementation update

The shared `FontFaceIdRegistry` now provides deterministic ordered snapshot
entries and validated restoration. Restore rejects duplicate keys, duplicate
IDs, IDs outside the reserved platform namespace and allocator overflow.

The Linux Fontconfig adapter now owns a versioned persistent registry file.
Its format is bounded to 4096 entries and 4 MiB, uses unambiguous hexadecimal
source-key encoding, rejects malformed or symlink-backed files, and enforces
owner-only permissions. Writes use a same-directory temporary file, file
sync, atomic rename and parent-directory sync. Invalid existing state fails
closed rather than being overwritten.

The adapter restores the registry during construction and stages identity
changes during enumeration. It persists and adopts the staged mapping only
after the complete source visitor transaction succeeds. This closes the
restart-stability implementation gap at the adapter level; the source crate
is still not a root workspace member and has not passed a Fedora build or
runtime validation. Tests are authored but not executed.

## Unified curated and platform catalog construction — implementation slice

The shared `FontCatalog` now exposes `load_with_source` as the single
construction path for the curated AureaOS manifest plus a platform inventory
source. Curated faces are loaded first, retaining their manifest-assigned IDs
and licensing/provenance metadata. The platform source then streams its
non-curated faces through the same bounded builder, including OpenType
variation metadata validation, duplicate identity checks and aggregate
resource accounting. The resulting immutable snapshot is built only after
both inputs complete successfully; a platform enumeration failure therefore
cannot publish a curated-only or partially populated replacement by accident.

The Linux Fontconfig adapter already excludes canonical paths belonging to
the curated manifest, so the two inputs do not duplicate the same physical
face. The shared API remains backend-neutral: it accepts the
`FontCatalogSource` contract and does not depend on Fontconfig.
`FontCatalogStore::refresh_with_source` now connects this construction path
to serialized generation refresh: it rebuilds the complete inventory off the
catalog pointer lock and atomically replaces the published snapshot only on
success. A failed platform enumeration leaves the previous snapshot intact.
This makes the complete inventory available to a service caller through one
snapshot, but it does not yet wire a long-lived font service, filesystem
change monitor, cross-process distribution or Settings UI. The new entry
points have been committed; no build or test execution is claimed.

## Fontconfig inventory change snapshots — implementation slice

The Linux adapter now exposes a deterministic `FontconfigInventorySnapshot`
for bounded worker-side polling. It records each non-curated face by
canonical file path and collection index, together with file size and
modification timestamp. Snapshot comparison detects ordinary font
installation, removal, replacement and collection-face changes. Curated
manifest files are excluded because their inventory is owned by the
repository/image manifest and is loaded separately.

The snapshot is deliberately metadata-based, not a cryptographic content
identity. A file replaced while preserving both size and modification time
may not be detected by polling alone. The service must therefore also react
to relevant Fontconfig configuration and font-directory notifications where
available, and may perform an explicit full refresh after package or user
font-management operations. Discovery and metadata reads belong on a bounded
worker; errors are surfaced and never treated as an unchanged inventory.

This slice provides change detection data, not a background watcher, timer,
debounce scheduler or cross-process notification channel. Those lifecycle
pieces must be owned by the future font service coordinator so a burst of
filesystem notifications results in one serialized `refresh_with_source`
transaction. Tests for snapshot equality, addition/removal and replacement
metadata are committed outside production source and have not been executed.
