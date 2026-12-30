<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Font and Text Pipeline Source Audit

**Date:** 30 December 2026  
**Scope:** shared font services, Terminal font backend, Panel Preview raster path, Panel Raster text contract and Shell text-service attachment.  
**Status:** source inspection completed for the paths listed below; integration and runtime verification remain pending.

## Executive finding

AureaOS already has the beginnings of the correct ownership model: `aurea-font-services` owns a renderer-independent catalog and immutable face handles, while Terminal keeps its renderer-specific shaping and rasterization behind a private adapter. However, the current source tree still contains two different concrete text engines:

- Aurea Terminal: HarfRust + Skrifa + Swash.
- Panel Preview: Rustybuzz + Fontdue.

Panel Preview does reuse the shared `FontCatalog` and primary `FontFaceHandle`, but it independently parses, shapes and rasterizes text. The shared font service has no production parser/shaper implementation wired into it yet. The existence of the shared catalog therefore does not mean that AureaOS already has one unified shaping/rasterization pipeline.

The immediate recommendation is **do not add another font engine and do not rewrite the Terminal backend**. First make the shared catalog/fallback service the common source of font identity and face data, then define a deliberate shared text-layout/shaping boundary where it is genuinely reusable. Keep rasterization and pixel composition private to each renderer.

## 1. Source inventory and findings

### 1.1 `aurea-font-services`

Inspected:
- `Aurea-APIs/aurea-font-services/Cargo.toml`
- `src/lib.rs`
- `src/catalog.rs`
- `src/face.rs`
- `src/face_cache.rs`
- `src/fallback.rs`
- `src/manifest.rs`

Current facts:

- The crate has no third-party dependencies in its manifest.
- `FontCatalog` is an immutable catalog snapshot with a generation, stable `FontFaceId` values and a primary face.
- `FontFaceHandle` carries immutable shared font bytes and renderer-independent metadata.
- The curated manifest lists seven installed faces: Noto Sans variable regular, Noto Sans variable italic, Noto Sans Symbols 2, Noto Sans Math, Noto Color Emoji, Source Code Pro regular and Source Code Pro bold.
- The loader reads only manifest paths, caps each file at 64 MiB and the catalog at 192 MiB, and skips absent optional faces while requiring the primary face.
- The catalog loader currently reads bounded bytes but does not itself parse or validate OpenType tables.
- `FontFaceParser` is an Aurea-owned adapter seam. `ParsedFaceCache` bounds entry count and retained parser memory, keys by catalog generation and face ID, and performs parsing outside the cache lock.
- `FontCoverageProvider` and `ParsedFontFace` define a shaping-aware whole-grapheme coverage seam. The default provider explicitly returns `Unverified`; the API does not falsely treat individual scalar cmap hits as proof that a complete grapheme is renderable.
- No concrete parser/shaper adapter is supplied by this crate in the inspected source.

**Decision: KEEP and complete.** This is the right boundary and should remain independent of HarfRust, Skrifa, Swash, Fontdue, Rustybuzz, Wayland and renderer pixel types. Implement a concrete private provider adapter only after agreeing which engine is authoritative and how it verifies complete-cluster output.

Important distinction: `FontFaceHandle` currently returns the immutable font bytes to private backend adapters. This is acceptable as an adapter seam, but consumers must not independently invent catalog discovery, family ranking or fallback rules around those bytes.

### 1.2 `aurea-terminal-wayland`

Inspected:
- `Cargo.toml`
- `src/font_backend/backend.rs`
- `src/font_backend/face.rs`
- `src/font_backend/family.rs`
- `src/font_backend/discovery.rs`
- `src/font_backend/shaping.rs`
- `src/font_backend/raster.rs`

Current direct font dependencies:

- `harfrust = 0.16.2`: OpenType shaping.
- `skrifa = 0.50.0`: font metadata and face classification/discovery.
- `swash = 0.2.11`: glyph scaling and rasterization, including configured color-outline and color-bitmap sources.

The implementation is behind `font_backend`; the public adapter returns Aurea-owned `TextShaper`, `ShapedTextRun` and `GlyphBitmap` types. The third-party font types do not appear in the public terminal text contract.

Specific observations:

- A loaded face validates the font through Skrifa, Swash and HarfRust. The face object retains font bytes and the HarfRust font.
- Shaping produces glyph IDs, UTF-8 cluster offsets, advances and offsets in font units.
- The backend maps glyph clusters to terminal cells, handles missing glyphs by trying fallback faces and preserves a visible primary missing-glyph signal when no fallback succeeds.
- Rasterization requests color outlines, color bitmaps and ordinary outlines; output is constrained by glyph dimensions and `MAX_GLYPH_BYTES`.
- Subpixel masks are not accepted; the terminal path uses alpha or RGBA glyph images.
- Font discovery currently recursively scans configured directories (or standard system/user font directories), with depth and file-count limits. This differs from the shared font-service contract, which calls for a curated catalog and no ambient scan on every renderer startup.
- Family priority and fallback selection are currently implemented locally in `family.rs`, rather than delegated to the shared catalog.
- The backend's current fallback check rejects shaped output containing glyph ID zero. It is an important practical check, but the complete grapheme and sequence policy still needs to be unified with the service-level `FontCoverageProvider`.

**Decision: KEEP / ISOLATE.** HarfRust + Skrifa + Swash is already integrated into the Terminal adapter and should not be replaced during this audit. The next integration step is to make the Terminal consume the shared catalog and deterministic fallback policy instead of independently discovering and ranking fonts. Keep its terminal-specific row/cell mapping and glyph rasterizer private.

Do not infer from the source audit that bidi, all emoji sequences, COLRv1, or every font variation is fully correct. The implementation path exists; full conformance and visual behavior have not been verified in this work.

### 1.3 `aurea-panel-preview`

Inspected:
- `Cargo.toml`
- `src/text/backend.rs`
- `src/text/shaping.rs`
- `src/text/raster.rs`

Current direct font dependencies:

- `fontdue = 0.9.5`: glyph rasterization.
- `rustybuzz = 0.14.1`: text shaping.

Panel Preview loads the shared `FontCatalog` and obtains its primary `FontFaceHandle`, but then constructs a Fontdue font and parses the same face through Rustybuzz for shaping. The shaping path explicitly sets left-to-right direction and documents that paragraph bidi itemization belongs in a shared text-layout path rather than this pixel adapter. Rasterization draws grayscale coverage into an RGBA target.

This means the shared catalog is reused, but the rendering engine is separate from Terminal's HarfRust/Skrifa/Swash stack.

**Decision: REVIEW / CONSOLIDATE.** Do not promote Fontdue + Rustybuzz into a second production engine. Treat Panel Preview as a developer-only renderer. Prefer an adapter that consumes the same approved shaping result contract and the same catalog/fallback decisions. If it intentionally remains a lightweight independent preview renderer, document that limitation explicitly and ensure it cannot become the source of truth for production typography.

No evidence in this audit establishes that Panel Preview is used in the production Shell frame path.

### 1.4 `aurea-panel-raster`

Inspected:
- `Cargo.toml`
- `src/text.rs`

The crate depends only on Aurea-owned API and Human Interfaces crates. It defines a renderer-neutral `TextPainter` trait, `TextRun` and `InkExtent`, plus plain-text wrapping/truncation helpers. The trait explicitly leaves glyph rasterization to an implementing renderer.

The current wrapping helper estimates width from character counts and applies a coarse CJK adjustment. It is not a shaping/layout engine and must not be treated as a substitute for script shaping, bidi analysis, font fallback or measured glyph advances.

**Decision: KEEP.** Maintain this technology-neutral drawing contract. Implementations should be supplied by a renderer adapter, not by adding font-engine dependencies to the panel-raster builder crate.

### 1.5 `aurea-text-services` and Shell attachment

Inspected:
- `Aurea-APIs/aurea-text-services/Cargo.toml`
- `README.md`
- `src/lib.rs`
- `src/text/mod.rs`
- `Aurea-Shell/aurea-shell/src/runtime/text.rs`
- `Aurea-Shell/aurea-shell/src/app/text_services.rs`

The crate currently owns the shared emoji service and text insertion contracts re-exported from `aurea-desktop-api`. Shell attaches this service and coordinates recent emoji and compositor text-insertion outcomes.

It has no direct shaping, rasterization, font parsing or font-discovery dependency.

**Decision: KEEP SEPARATE.** Do not turn `aurea-text-services` into a font engine. Its domain is text capabilities and orchestration, not the low-level font catalog or renderer pixel pipeline.

## 2. Dependency decisions

| Dependency | Current role in inspected source | Decision |
|---|---|---|
| HarfRust | Terminal shaping | KEEP / isolate behind Terminal adapter |
| Skrifa | Terminal font metadata, discovery and face validation | KEEP / integrate with shared catalog adapter |
| Swash | Terminal glyph rasterization | KEEP / isolate behind Terminal adapter |
| Rustybuzz | Panel Preview shaping | REVIEW / avoid second production shaping stack |
| Fontdue | Panel Preview grayscale rasterization | REVIEW / keep preview-only unless a concrete shared requirement justifies it |
| `aurea-font-services` | Shared immutable catalog, metadata, fallback and parser-cache contracts | KEEP / complete |
| `aurea-text-services` | Emoji, text insertion and text-domain orchestration | KEEP separate |
| `aurea-panel-raster` | Renderer-neutral text drawing contract and simple helpers | KEEP |

No dependency is approved for removal solely from this document. The Preview dependencies may remain necessary for that developer tool until its renderer is migrated or explicitly retained as an isolated reference implementation.

## 3. Target ownership model

1. **Font inventory and face identity — `aurea-font-services`.** One catalog generation, curated font manifest, immutable face handles, deterministic matching, whole-grapheme fallback results and shared resource budgets.
2. **Text-domain capabilities — `aurea-text-services`.** Emoji, insertion, text preferences and future text capabilities. It does not own glyph rendering.
3. **Text analysis and shaping — Aurea-owned contract plus one selected shaping implementation.** Keep third-party shaper types private. Resolve script and bidi context before splitting into renderer-specific runs; never let a renderer's local family preference become a competing global fallback policy.
4. **Terminal geometry — `aurea-terminal-wayland` / Terminal text contract.** Terminal rows, columns, wide-cell ownership, cluster-to-cell mapping, cursor and selection semantics remain AureaOS-owned.
5. **Rasterization — renderer adapters.** Swash remains in the Terminal backend. A renderer may have a different pixel target, but it must consume compatible catalog and shaping/fallback decisions. Color glyph format and alpha semantics must be explicit.
6. **Panel builders — `aurea-panel-raster`.** Consume a `TextPainter`; do not acquire a font database or third-party font engine.
7. **Preview — `aurea-panel-preview`.** Developer-only adapter; not the canonical production text pipeline.

A single shared service does not require forcing every renderer to use the same rasterizer. It requires one source of truth for font identity and fallback, stable Aurea-owned text contracts, and deliberate compatibility between shaping outputs and each renderer's pixel adapter.

## 4. Gaps to close, in order

### A. Remove duplicate discovery and family policy

- Adapt Terminal's backend initialization to receive a ready `FontCatalog` snapshot.
- Stop using recursive ambient font discovery as the production source of truth once the catalog integration is complete.
- Move family/weight/style matching and fallback candidate ordering to the shared service.
- Preserve Terminal-specific monospace preference as an explicit `FontRequest`, not a second hidden catalog.

### B. Implement a real coverage provider

- Implement a private parser/shaper adapter for `FontFaceParser` and `ParsedFontFace`.
- Verify coverage for complete extended grapheme clusters, not only scalar cmap membership.
- Keep `Unverified` distinct from `Missing`; do not claim a face covers a sequence when the backend cannot prove it.
- Ensure fallback accounts for language/script and emoji/text presentation when the available metadata and shaping implementation support those hints.

### C. Define the shared shaping boundary

- Specify input as bounded text with explicit direction/script/language context and style runs.
- Specify output glyph IDs, UTF-8 cluster ranges, advances, offsets and missing-cluster reporting.
- Resolve bidi at the correct paragraph or terminal-row scope before visual run shaping.
- Keep terminal cell mapping outside the shared generic text engine.
- Do not expose HarfRust, Rustybuzz, Skrifa or Swash types in public Aurea APIs.

### D. Reconcile Panel Preview

- Decide whether Preview should use the production shaping adapter or remain a deliberately limited LTR developer renderer.
- Avoid maintaining Fontdue + Rustybuzz as a second supported production stack.
- Preserve the developer tool's ability to render PNGs without making its output authoritative for actual compositor typography.

### E. Resource and correctness gates

Before production integration, verify:
- Latin shaping, kerning and combining marks.
- Arabic and Hebrew bidi, including mixed-direction text.
- CJK coverage and terminal wide-cell mapping.
- Emoji ZWJ sequences, flags, keycaps, variation selectors and skin-tone modifiers.
- Noto Color Emoji bitmap/color glyph behavior and the actual COLR version(s) in shipped fonts.
- Variable font axes and style selection where required by the Aurea font manifest.
- Malformed font files, unsupported tables, missing clusters and bounded allocation behavior.
- Cache generation invalidation, concurrency and eviction/resource-pressure semantics.
- Rendering at relevant DPI/output scales and correct Alpha8/RGBA8 compositing.

## 5. Work explicitly not authorized by this audit

- Do not remove HarfRust, Skrifa or Swash from Terminal.
- Do not add COSMIC Text, GTK, Qt, Pango or another desktop toolkit as a replacement.
- Do not make `aurea-text-services` own font rendering.
- Do not move terminal grid/cell ownership into a third-party paragraph engine.
- Do not add a font daemon or process boundary without a demonstrated lifecycle/security requirement.
- Do not remove Preview's dependencies until its intended role and replacement are decided.
- Do not modify the existing rendering path as part of this source-audit commit.
- No build, test, CI, ISO or hardware verification was run for this audit.

## 6. Source files inspected

- `Aurea-APIs/aurea-font-services/Cargo.toml`
- `Aurea-APIs/aurea-font-services/src/lib.rs`
- `Aurea-APIs/aurea-font-services/src/catalog.rs`
- `Aurea-APIs/aurea-font-services/src/face.rs`
- `Aurea-APIs/aurea-font-services/src/face_cache.rs`
- `Aurea-APIs/aurea-font-services/src/fallback.rs`
- `Aurea-APIs/aurea-font-services/src/manifest.rs`
- `Aurea-APIs/aurea-text-services/Cargo.toml`
- `Aurea-APIs/aurea-text-services/README.md`
- `Aurea-APIs/aurea-text-services/src/lib.rs`
- `Aurea-APIs/aurea-text-services/src/text/mod.rs`
- `Aurea-Terminal/aurea-terminal-wayland/Cargo.toml`
- `Aurea-Terminal/aurea-terminal-wayland/src/font_backend/backend.rs`
- `Aurea-Terminal/aurea-terminal-wayland/src/font_backend/face.rs`
- `Aurea-Terminal/aurea-terminal-wayland/src/font_backend/family.rs`
- `Aurea-Terminal/aurea-terminal-wayland/src/font_backend/discovery.rs`
- `Aurea-Terminal/aurea-terminal-wayland/src/font_backend/shaping.rs`
- `Aurea-Terminal/aurea-terminal-wayland/src/font_backend/raster.rs`
- `Aurea-Platform/aurea-panel-preview/Cargo.toml`
- `Aurea-Platform/aurea-panel-preview/src/text/backend.rs`
- `Aurea-Platform/aurea-panel-preview/src/text/shaping.rs`
- `Aurea-Platform/aurea-panel-preview/src/text/raster.rs`
- `components/aurea-panel-raster/Cargo.toml`
- `components/aurea-panel-raster/src/text.rs`
- `Aurea-Shell/aurea-shell/src/runtime/text.rs`
- `Aurea-Shell/aurea-shell/src/app/text_services.rs`
- Existing architecture references: `AUREA-FONT-SERVICE-CONTRACT.md`, `AUREA-TERMINAL-TEXT-BACKEND-EVALUATION.md`, `AUREA-TERMINAL-TEXT-RENDERING.md`

## Implementation update — Terminal chrome font catalog adoption

A first narrow integration slice has now been committed:

- `aurea-terminal-wayland` declares a path dependency on `aurea-font-services`.
- `font_backend/ui_font.rs` now loads the curated catalog from `AUREA_FONT_ROOT`, defaulting to `/usr/share/fonts/aureaos`, and obtains the catalog's primary face (Noto Sans) for proportional window-chrome text.
- The face bytes and manifest face index are passed into the existing private Terminal `Face` adapter, which continues to validate and serve HarfRust, Skrifa and Swash.
- The UI font no longer performs its own recursive ambient font discovery or maintains a separate preferred-family ranking.
- The unit test was narrowed to the proportional measurement/drawing behavior and now treats an absent curated AureaOS font installation as an unavailable local fixture. It was not executed.

This change intentionally affects only proportional chrome text. The monospace terminal grid still uses the existing Terminal discovery/family backend because the current shared manifest does not yet represent the full monospace style and fallback inventory needed to preserve its behavior. No existing font engine was removed and no shaping/rasterization algorithm was changed.

## Implementation update — Terminal monospace grid now uses the curated catalog

A second implementation slice has been committed:

- With no explicit developer font directories, `FontBackend` now loads the curated `FontCatalog` instead of recursively scanning all system and user font directories.
- Primary monospace selection checks actual Skrifa monospace metrics and follows the catalog's curated family preference, selecting Source Code Pro when present.
- The catalog's Source Code Pro regular and bold faces populate the real style slots. Missing italic and bold-italic variants continue to use the existing synthetic Swash styling path.
- Fallback faces are loaded in a deterministic catalog order: Noto Sans Symbols 2, Noto Color Emoji, Noto Sans Math and Noto Sans. The existing per-cell HarfRust missing-glyph fallback and bounded Swash glyph cache remain unchanged.
- Explicit `FontBackendConfig.directories` still uses the old bounded discovery path for developer-supplied font directories. This is an intentional compatibility escape hatch, not the production default.
- The UI chrome font and monospace grid now both obtain face bytes from the same curated service catalog. The shaping and rasterization adapters remain private to Terminal.

The curated manifest still contains only Source Code Pro regular and bold; no italic font path has been invented. This slice does not yet replace the existing per-cell fallback selection with `FontCoverageProvider`, and does not establish full grapheme/emoji sequence correctness.

No build or tests were run. The updated source has been committed and the files were read back from GitHub; compile-time and runtime behavior remain unverified.

## Implementation update — shared whole-grapheme fallback connected to Terminal

A third implementation slice has now been committed:

- Terminal's catalog-backed family loader retains an explicit `FontFaceId → loaded face index` map for every catalog face that it successfully loads. This makes the selected shared-service face identity resolvable to the exact private HarfRust/Swash face used for drawing.
- Added a private Terminal adapter implementing `FontFaceParser` and `ParsedFontFace`. It keeps HarfRust behind the Terminal boundary and reports only the shared `CoverageStatus`.
- Production Terminal fallback now calls `FontCatalog::fallback_for_cluster_with` and the shared `CachedFontCoverage`; a fallback is accepted only when shaping the complete supplied cell grapheme yields non-empty output, no `.notdef` glyphs and one shared HarfRust cluster.
- The parsed-face cache is bounded to 16 entries and 128 MiB of retained font bytes. It is generation-aware through the existing shared service cache.
- A selected fallback face is resolved through the explicit catalog-ID map before Terminal shapes and rasterizes it. The shared API never receives a renderer object or a glyph bitmap.
- The explicit developer-directory compatibility path remains separate and continues to use its existing local candidate fallback logic.

Important boundary: this validates the complete string passed by Terminal for one cell. It does not yet prove that the terminal grid's upstream cell segmentation always supplies exactly one extended grapheme cluster, nor that every color-emoji presentation is rendered as intended. The request currently supplies no language/script hints and does not request emoji presentation explicitly. Those require a later integration with the terminal cell model and text-run metadata; they are not silently inferred here.

No build or tests were run. The commits and source files were read back from GitHub; compile-time and runtime behavior remain unverified.

## Final status

The first three implementation slices are committed: **Terminal chrome UI font → curated monospace grid/fallback inventory → shared whole-grapheme fallback adapter**. The next code slice is to verify the terminal cell-to-grapheme contract and pass reliable language/script/emoji-presentation metadata into shared fallback requests. Explicit developer font directories remain supported as an opt-in compatibility path.

## Implementation update — terminal cell boundary verified and fallback inventory closed

The next source inspection confirmed that the terminal grid already has an explicit extended-grapheme ownership model:

- `aurea-terminal-screen/src/grapheme.rs` uses `unicode-segmentation` to decide whether an incoming scalar extends the previous cell's existing extended grapheme cluster.
- `Grid::write_char` appends extending scalars to the previous leading cell; otherwise it creates a new leading cell. Zero-width scalars also follow the append path.
- `TextRunCell` documents that each leading cell owns its text and that continuation cells are omitted. `TextRun::validate` documents the screen-model invariant that one extended grapheme is stored per leading cell.
- The shaping backend therefore receives the cell's complete grapheme string, not an arbitrary scalar fragment, on the production grid path. The earlier caveat is narrowed: the contract is explicit and the write path implements incremental joining. Full Unicode conformance still needs test/runtime validation, particularly around control sequences, cursor movement and unusual combining input.

A concrete catalog mapping gap was also fixed in the Terminal family loader:

- Shared fallback selection may select the curated Noto Sans italic face.
- The Terminal loader previously loaded only the normal Noto Sans fallback, so the selected catalog ID could have no corresponding private loaded-face index.
- The loader now loads the curated Noto Sans italic face as an additional fallback and records its exact `FontFaceId → loaded face index` mapping. The fallback resolver can therefore draw the face the shared catalog actually selected.

The current `TextRun` contract does not carry language or script metadata, and it does not carry an explicit emoji-presentation preference. The fallback request still uses `None` for language/script and `false` for emoji presentation. These values are intentionally not guessed from arbitrary cell strings. A follow-up should introduce metadata only at the layer that can provide it reliably, without changing terminal cell ownership or inferring locale from process state.

The family-loader change was committed as `2e675bd076ee74ccfbd2ec5d38c95d67ca33c8ae`. No build, test, formatting, CI, ISO or hardware validation was run.


## Implementation update — Linux Fontconfig adapter scaffold

A first source-only implementation slice has been committed under
`Aurea-Platform/aurea-fontconfig-linux/`:

- `discovery.rs` enumerates Fontconfig-visible face patterns using an explicit
  object set for family, file, collection index, style, weight, slant, full
  name, PostScript name and font format.
- Fontconfig file paths are canonicalized and faces are ordered/deduplicated
  by canonical file identity plus collection face index. Family aliases for
  the same physical face therefore do not create duplicate catalog entries.
- Fontconfig weight/slant values are normalized into the renderer-independent
  `FontFaceInfo` model.
- `source.rs` adapts discovered faces to `FontCatalogSource`, retains an
  in-memory `FontFaceIdRegistry` across refreshes, skips the curated manifest
  files so their original license/provenance metadata remains authoritative,
  and reads bytes under the same 64 MiB per-file and 192 MiB aggregate limits.
- Font files are opened from canonical paths with `O_NOFOLLOW` for the final
  path component, checked as regular files, and verified not to change size
  during the bounded read.

This is deliberately a source scaffold, not yet an active workspace crate:
the root workspace membership and `Cargo.lock` have not been changed. The
adapter manifest is isolated with the workspace Rust floor recorded locally.
The reviewed `fontconfig = 0.11.0` dependency must be resolved by Cargo on
Fedora and the resulting lockfile committed before the crate is registered
as a workspace member. No lockfile was edited by hand.

Known implementation boundary: Fontconfig's `list_fonts` API materializes a
native `FontSet` before Rust can cap the accepted records. The adapter limits
accepted descriptors and font-byte retention, but this API does not provide
a streaming inventory allocation guarantee. The platform source is also
currently process-lifetime stable only: the existing face-ID registry is
in-memory, and durable restart-stable identity remains a separate service
requirement. Neither runtime behavior nor compile correctness is claimed;
no build, test, CI, ISO or hardware validation was run.


## Implementation update — persistent Linux platform face identities

The next slice closes the restart-stability gap in the Fontconfig adapter:

- The shared `FontFaceIdRegistry` now exports deterministic ordered entries
  and can restore a registry from a validated snapshot. Restore rejects
  duplicate source keys, duplicate IDs, IDs outside the reserved platform
  namespace and allocator overflow.
- Added `identity_store.rs` to the Linux adapter. It stores a versioned
  source-key-to-ID mapping, encodes source identities without delimiter
  ambiguity, caps the file at 4 MiB / 4096 entries, rejects malformed or
  symlink-backed stores, and requires owner-only file permissions.
- Updates use a same-directory temporary file, `fsync`, atomic rename and
  parent-directory sync. A malformed existing registry is not silently
  replaced with an empty one.
- `FontconfigCatalogSource::new` now requires the registry path and restores
  the mapping on startup. Each refresh stages registry changes separately;
  IDs are persisted only after source enumeration and the catalog visitor
  have completed successfully. The live in-memory registry is replaced only
  after the durable save succeeds.
- Added external test cases for snapshot round-trip, monotonic next allocation,
  duplicate/colliding identity rejection, invalid curated namespace, file
  permissions, malformed-file preservation and final-symlink rejection.

The shared registry snapshot API and its tests are committed separately from
the Linux adapter's filesystem persistence. The adapter remains isolated from
the root workspace and Cargo.lock pending a Fedora Cargo resolution of the
pinned Fontconfig dependency. No build, test, formatter, CI, ISO or hardware
validation was run; all newly authored test cases remain unexecuted.
