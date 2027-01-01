# AureaOS Emoji & Sticker Asset Plan

This document is the import checklist for the first-party Emoji Picker and media library.

## Current Unicode/CLDR data status

The official Unicode Emoji 18.0 data set and CLDR 49.1 English/Italian
annotations are now retained in the repository under `assets/emoji/data/`.
The exact upstream commits, per-file SHA-256 digests, byte lengths and
Unicode License V3 notice are recorded in
`assets/emoji/metadata/source-manifest.toml` and
`assets/emoji/licenses/UNICODE-LICENSE.txt`.

This completes source acquisition for the catalog inputs only. The generated
Rust catalog is still the 25-entry bootstrap sample until the deterministic
generator is run against these retained files and its output is reviewed.
Static and animated emoji artwork imports, the dedicated color-font renderer
and full picker integration remain separate unfinished work.


## Planned acquisition window

Target: Friday 11 December or Saturday 12 December 2026.

Do not fetch assets from unofficial mirrors. Record the upstream revision, retrieval date, checksums and license files for every imported collection.

## Existing AureaOS font integration — do not blindly redownload

The Noto Color Emoji font is now tracked in the repository at
`Aurea-Design/fonts/source/google-fonts/noto-color-emoji/NotoColorEmoji.ttf`,
with its matching `LICENSE` file alongside it. The Fedora image hook reads it from the repository snapshot under `$SOURCE`, installs it into `/usr/share/fonts/aureaos/noto-color-emoji/`, registers the Emoji fontconfig alias and verifies the font family with `fc-query`.

The exact upstream release/commit and acquisition checksum are not yet recorded in this plan. Before replacing or supplementing the tracked font:
1. Inspect the tracked source file and record its SHA-256/version metadata.
2. Compare it with the selected official Noto Emoji release.
3. Reuse it if it matches; replace it only if outdated or incomplete, preserving the OFL and copyright notices.
4. Do not mistake this single color font for the complete static SVG/PNG emoji artwork collection. The compositor's current fontdue path does not render the font's color bitmap glyph tables as full-color emoji; a dedicated color-glyph path and the separate static/animated artwork imports remain distinct work.

## Unicode data and compatibility baseline

- Baseline: Unicode Emoji 18.0 / UTS #51 and the matching CLDR emoji annotations and ordering.
- Official charts: https://unicode.org/emoji/charts-18.0/
- Official specification: https://www.unicode.org/reports/tr51/
- Machine-readable Unicode data: https://www.unicode.org/Public/emoji/18.0/
- Use the Unicode/CLDR top-level picker groups, in order: Smileys & Emotion; People & Body; Animals & Nature; Food & Drink; Travel & Places; Activities; Objects; Symbols; Flags.
- "All" and "Recently used" are AureaOS convenience views, not Unicode categories.
- Skin-tone modifiers, hair components, gender variants and ZWJ combinations are Unicode-defined components/sequences. They must be exposed as variants of their base emoji where applicable, not as invented top-level groups.
- Import the version-matched machine-readable files (including emoji-test.txt, emoji-sequences.txt, emoji-zwj-sequences.txt and emoji-variation-sequences.txt) and CLDR short names/keywords/order. Keep the Unicode/CLDR version and source checksums pinned in the asset manifest.
- Never claim the curated in-code sample catalog is the complete Unicode repertoire. The full catalog is generated from the pinned official data files.

## Approved upstream sources

### Noto Emoji font and static artwork

- Upstream: https://github.com/googlefonts/noto-emoji
- Official project documentation: https://github.com/googlefonts/noto-emoji/blob/main/README.md
- Font: `2D/fonts/NotoColorEmoji.ttf`
- Font license: SIL Open Font License 1.1. Preserve the exact license and copyright notices. The font may be bundled with AureaOS but must not be sold by itself; modified font versions must observe the Reserved Font Name terms.
- SVG/PNG artwork and most tools: Apache License 2.0. Preserve the relevant license and copyright notices.
- Flag artwork: inspect the separate `third_party/region-flags` licensing information; do not assume the general artwork license applies to every flag file.
- Metadata: https://github.com/googlefonts/emoji-metadata — inspect its own license before bundling any metadata.

### Animated Noto Emoji

- Official documentation: https://googlefonts.github.io/noto-emoji-files/?view=docs
- Official collection: https://googlefonts.github.io/noto-emoji-files/
- License: CC BY 4.0. Preserve attribution, source links and license information for each imported asset.
- Available 2D formats documented upstream: SVG, Lottie JSON, WebP and GIF. The collection is not currently offered as one complete bulk download, and not all Unicode emoji have animations.
- Prefer GIF/WebP for the current AureaOS bounded animation pipeline. Keep SVG/Lottie as future formats unless a suitable, maintained runtime is selected and reviewed.

## Explicit exclusions until separately cleared

- Gboard / Emoji Kitchen combinations and stickers: do not redistribute based solely on their availability in Google's keyboard or apps.
- Arbitrary GIF catalogs and user-uploaded reaction images: each asset may have a separate rightsholder and license.
- Third-party sticker packs: require an explicit redistribution license compatible with AureaOS.
- Animated wallpaper: remains unsupported by product policy.

## Repository layout after acquisition

Keep upstream resources separate from generated/runtime indexes:

- `assets/emoji/noto/static/` — approved static SVG/PNG artwork, retaining upstream structure where practical.
- `assets/emoji/noto/animated/` — approved Animated Noto GIF/WebP assets.
- `assets/emoji/noto/metadata/` — approved Unicode names, keywords and shortcode metadata.
- `assets/emoji/noto/licenses/` — exact upstream license texts, copyright notices and attribution records.
- `assets/emoji/manifest.toml` — pinned upstream revisions, file paths, SHA-256 checksums, media type, license identifier and attribution.

Do not duplicate the font if the existing installed Noto Color Emoji font is already the exact selected revision. Compare version metadata and checksums first.

## Integration requirements

1. Keep the existing Noto Color Emoji font rendering path as the canonical text fallback.
2. Use Noto static artwork for picker tiles where it provides a better result than font glyph rendering; avoid maintaining two competing visual styles for the same asset without a deliberate reason.
3. Feed animated GIF/WebP assets through the existing bounded `aurea-media` decoder and compositor visibility/deadline lifecycle.
4. Never autoplay animations in hidden panels or background surfaces.
5. Keep attribution discoverable in system About / Open Source Notices and retain per-asset provenance in the manifest.
6. Asset import is not feature completion: the Emoji Picker still needs interactive search, categories, recents, pointer selection, trusted focused-client insertion and an actual UI consumer for animated media.

## Import acceptance checklist

- [ ] Pin exact upstream commit/release for each collection.
- [ ] Download only from the official sources above.
- [ ] Preserve every applicable license and copyright notice.
- [ ] Verify per-directory/per-asset license exceptions, especially flags and metadata.
- [ ] Generate SHA-256 checksums and the asset manifest.
- [ ] Enforce file size, dimensions, frame count and decoded pixel/output limits.
- [ ] Deduplicate assets and map them to Unicode grapheme sequences.
- [ ] Confirm the installed Noto font revision before replacing or duplicating it.
- [ ] Wire static and animated assets into the real Emoji Picker UI.
- [ ] Validate attribution and notices in the shipped ISO.
