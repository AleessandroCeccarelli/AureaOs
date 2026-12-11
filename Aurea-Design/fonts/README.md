<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Typography Resources

This directory contains the retained source font assets and their upstream notices. Fedora provides fontconfig/FreeType infrastructure; AureaOS packages the repository-managed font files into its image. Bundling a family does not, by itself, approve it as the final system default.

## Managed font stack

| Family | AureaOS role | Runtime source | License |
|---|---|---|---|
| Noto Sans Variable | Bundled sans-serif candidate for interface/display use; final system-default selection remains open | `source/google-fonts/noto-sans/` | SIL Open Font License 1.1 |
| Source Code Pro | Monospaced and developer-facing family | `source/adobe/source-code-pro/` | SIL Open Font License 1.1 |
| Noto Color Emoji | Color emoji fallback | `source/google-fonts/noto-color-emoji/` | SIL Open Font License 1.1 |
| Noto Sans Symbols 2 | Supplementary Unicode symbols | `source/google-fonts/noto-sans-symbols-2/` | SIL Open Font License 1.1 |
| Noto Sans Math | Mathematical glyph coverage | `source/google-fonts/noto-sans-math/` | SIL Open Font License 1.1 |

The upstream font family names and notices are preserved. AureaOS does not rename third-party fonts or claim authorship of their designs.

## Image integration

`tools/iso/fedora/config.sh` installs all seven selected font files from this repository into `/usr/share/fonts/aureaos`, installs their upstream notices, registers AureaOS Fontconfig preferences and refreshes the font cache. Fedora supplies only the font loading infrastructure, not the font payloads.

## Structure

- `source/google-fonts/` — retained Noto families and upstream notices.
- `source/adobe/` — retained Source Code Pro files and upstream notice.
- `generated/` — reserved for reproducible subsets or future generated runtime packages.

## Design and maintenance rules

- Keep source font binaries and their upstream licenses together and unchanged.
- Update the repository source assets and this documentation together when the selected stack changes.
- Keep the current sans-serif candidate and monospaced family aligned with typography tokens, while treating the final system font decision as open.
- Ship Noto Color Emoji from the repository source tree; do not delegate the bundled emoji fallback to Fedora packages.
- Validate glyph coverage, readability and scaling before changing the stack.
- A future original AureaOS type family may be considered separately; it is not a prerequisite for the current desktop.
