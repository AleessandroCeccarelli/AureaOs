<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Typography Resources

This directory retains the AureaOS-selected source fonts and their upstream notices. Fedora provides the font infrastructure and the maintained Noto Color Emoji runtime package; AureaOS owns the interface typography policy and validates the selected families in the Live image.

## Managed font stack

| Family | AureaOS role | Runtime source | License |
|---|---|---|---|
| Noto Sans Variable | Primary interface and display family | `source/google-fonts/noto-sans/` | SIL Open Font License 1.1 |
| Source Code Pro | Monospaced and developer-facing family | `source/adobe/source-code-pro/` | SIL Open Font License 1.1 |
| Noto Color Emoji | Color emoji fallback | Fedora RPM `google-noto-color-emoji-fonts` | SIL Open Font License 1.1 |
| Noto Sans Symbols 2 | Supplementary Unicode symbols | `source/google-fonts/noto-sans-symbols-2/` | SIL Open Font License 1.1 |
| Noto Sans Math | Mathematical glyph coverage | `source/google-fonts/noto-sans-math/` | SIL Open Font License 1.1 |

The upstream font family names and notices are preserved. AureaOS does not rename third-party fonts or claim authorship of their designs.

## Image integration

The Fedora KIWI image configuration uses Fedora's signed `google-noto-color-emoji-fonts` package for color emoji. AureaOS no longer copies its retained `NotoColorEmoji.ttf` source file into the Live image. Fedora's package supplies the maintained COLRv1 font at `/usr/share/fonts/google-noto-color-emoji-fonts/Noto-COLRv1.ttf`; the image configuration checks the RPM, font metadata and `emoji` Fontconfig fallback.

The other selected families (Noto Sans, Noto Sans Symbols 2, Noto Sans Math and Source Code Pro) remain retained in Human Interfaces with their upstream notices. `tools/iso/fedora/config.sh` installs those project-selected files, registers AureaOS fontconfig preferences and refreshes the font cache. Fedora remains the source of the color emoji runtime font, while AureaOS retains its own interface typography policy.

## Structure

- `source/google-fonts/` — retained Noto families and upstream notices.
- `source/adobe/` — retained Source Code Pro files and upstream notice.
- `generated/` — reserved for reproducible subsets or future generated runtime packages.

## Design and maintenance rules

- Keep source font binaries and their upstream licenses together and unchanged.
- Update the repository source assets and this documentation together when the selected stack changes.
- Keep UI and display tokens aligned with Noto Sans and monospaced tokens aligned with Source Code Pro.
- Use Fedora's maintained Noto Color Emoji RPM for color emoji; preserve Symbols 2 and Math as explicit supplementary coverage.
- Validate glyph coverage, readability and scaling before changing the stack.
- A future original AureaOS type family may be considered separately; it is not a prerequisite for the current desktop.
