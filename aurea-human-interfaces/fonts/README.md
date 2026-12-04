<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Typography Resources

This directory is the source of truth for the font files selected and shipped by AureaOS. Fedora provides the font infrastructure (fontconfig and the system font-loading stack); AureaOS owns the selection, versions, installation paths, fallback policy and licensing records for its interface typography.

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

The Fedora KIWI image configuration deliberately does not install Fedora's `google-noto-sans-fonts` package as the source of AureaOS typography.

During image configuration, `tools/iso/fedora/config.sh` copies the retained repository font files into `/usr/share/fonts/aureaos/`, installs their upstream notices under `/usr/share/licenses/aureaos-fonts/`, registers AureaOS fontconfig preferences, and refreshes the font cache. The image therefore receives the exact font assets reviewed and retained in this repository. The `sans-serif`, `monospace`, `emoji`, `symbols` and `math` generic families are explicitly resolved against the AureaOS-managed families, and the image configuration checks that each resolution points back to `/usr/share/fonts/aureaos/`.

Fedora's `fontconfig` remains the system infrastructure used to discover and resolve fonts. It is not the authority that chooses or downloads AureaOS's interface families.

## Structure

- `source/google-fonts/` — retained Noto families and upstream notices.
- `source/adobe/` — retained Source Code Pro files and upstream notice.
- `generated/` — reserved for reproducible subsets or future generated runtime packages.

## Design and maintenance rules

- Keep source font binaries and their upstream licenses together and unchanged.
- Update the repository source assets and this documentation together when the selected stack changes.
- Keep UI and display tokens aligned with Noto Sans and monospaced tokens aligned with Source Code Pro.
- Preserve Noto Color Emoji, Symbols 2 and Math as explicit supplementary coverage.
- Validate glyph coverage, readability and scaling before changing the stack.
- A future original AureaOS type family may be considered separately; it is not a prerequisite for the current desktop.
