<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Bundled font source pins

These are the exact versions identified in the tracked font binaries' OpenType
name tables. The release/source pins below describe the upstream source; the
Git blob object IDs in `GIT-BLOBSUMS` identify the exact byte-for-byte files retained
in this repository. They use Git's blob hashing format (SHA-1 over the blob header
and file bytes), not standalone SHA-256 checksums.

| Family / face | Embedded version | Official upstream pin | License |
|---|---:|---|---|
| Noto Sans variable upright + italic | 2.015 | [NotoSans-v2.015](https://github.com/notofonts/latin-greek-cyrillic/releases/tag/NotoSans-v2.015), source commit `c4a321e123e4d4ff315f57f4e0adf294fe3a95be` | OFL-1.1 |
| Noto Color Emoji | 2.057 | [Noto Emoji Unicode 18.0 release](https://github.com/googlefonts/noto-emoji/releases/tag/v2026-09-24-unicode18_0); embedded source revision `fc4ca365e7c20e78278ae702aa20434bfe704c8f` | OFL-1.1 |
| Noto Sans Symbols 2 | 2.008 | [NotoSansSymbols2-v2.008](https://github.com/notofonts/symbols/releases/tag/NotoSansSymbols2-v2.008), source commit `25b00f0d3f40873a005287514ba2a48558655314` | OFL-1.1 |
| Noto Sans Math | 3.000 | [NotoSansMath-v3.000](https://github.com/notofonts/math/releases/tag/NotoSansMath-v3.000), source commit `00e9941d95b2a355399a66f3990ffde6e4985676` | OFL-1.1 |
| Source Code Pro Regular + Bold | 2.042 | [Adobe Source Code Pro release](https://github.com/adobe-fonts/source-code-pro/releases/tag/2.042R-u%2F1.062R-i%2F1.026R-vf) | OFL-1.1 |

## Integrity and structural inspection

The current repository copies were retrieved as base64 from the GitHub file
blobs and inspected without modifying them. All seven files have a valid
TrueType sfnt signature, a readable OpenType table directory, every declared
table range lies within the file, and the expected family/style name records
are present. The required structural tables were found:

- Noto Sans upright/italic: `cmap`, `fvar`, `glyf`, `gvar`, `GSUB`, `GPOS`.
- Noto Color Emoji: `cmap`, `CBDT`, `CBLC`, `GSUB`.
- Noto Sans Symbols 2: `cmap`, `glyf`, `GSUB`, `GPOS`.
- Noto Sans Math: `cmap`, `MATH`, `glyf`, `GSUB`, `GPOS`.
- Source Code Pro: `cmap`, `glyf`, `GSUB`, `GPOS`.

This is a structural sanity check, not a full FontBakery run, full OpenType
sanitizer pass, visual glyph-coverage review or runtime rendering validation.
Those checks remain part of the separately authorized Fedora validation
campaign. The ISO build recomputes each Git blob object ID from the file bytes before installation. These SHA-1 object IDs detect accidental or unintended content changes; they are not a cryptographic signature or a substitute for signed upstream releases.

## Emoji format note

The repository copy of Noto Color Emoji is the upstream CBDT/CBLC bitmap-color
font, version 2.057. Fedora's current package builds a COLRv1 font under a
different installed filename. AureaOS must use its pinned repository copy and
must not accidentally resolve the Fedora copy. The Swash rasterizers in UI
Paint and Aurea Terminal request color-bitmap sources and accept color images.
However, UI Paint currently loads one selected face for a text run and does
not yet route complete grapheme clusters through the shared fallback service.
Therefore, the font's presence and rasterizer support do not yet establish
end-to-end color emoji rendering across the compositor and all applications.
