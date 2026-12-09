# AureaOS Emoji & Sticker Asset Plan

This document is the import checklist for the first-party Emoji Picker and media library.

## Planned acquisition window

Target: Friday 11 December or Saturday 12 December 2026.

Do not fetch assets from unofficial mirrors. Record the upstream revision, retrieval date, checksums and license files for every imported collection.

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
