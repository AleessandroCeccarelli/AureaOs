<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Typography Resources

This directory contains the complete AureaOS-selected source font stack and its upstream notices. Fedora provides fontconfig/FreeType infrastructure only; AureaOS owns, packages and validates every selected runtime font.

## Managed font stack

| Family | AureaOS role | Runtime source | License |
|---|---|---|---|
| Noto Sans Variable | Primary interface and display family | `source/google-fonts/noto-sans/` | SIL Open Font License 1.1 |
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
- Keep UI and display tokens aligned with Noto Sans and monospaced tokens aligned with Source Code Pro.
- Ship Noto Color Emoji from the repository source tree; do not delegate selected runtime fonts to Fedora packages.
- Validate glyph coverage, readability and scaling before changing the stack.
- A future original AureaOS type family may be considered separately; it is not a prerequisite for the current desktop.
