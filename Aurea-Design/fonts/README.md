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

## Complete repository catalog

The repository currently retains seven font files across five font families. Their embedded name-table versions were inspected from the actual tracked binaries: Noto Sans 2.015, Noto Color Emoji 2.057, Noto Sans Symbols 2 2.008, Noto Sans Math 3.000 and Source Code Pro 2.042. The Noto Color Emoji file identifies upstream source revision `fc4ca365e7c20e78278ae702aa20434bfe704c8f` in its version string. The other release pins are recorded in `SOURCES.md`.

- Noto Sans — variable upright and variable italic faces.
- Source Code Pro — regular and bold faces.
- Noto Color Emoji — color emoji face.
- Noto Sans Symbols 2 — supplementary symbol face.
- Noto Sans Math — mathematical face.

All seven faces are represented in `aurea-font-services`' curated manifest. The
catalog exposes the distinct family inventory as well as the individual faces,
so the future Settings → Fonts picker can show every repository-managed family
and its available styles. Specialized families (emoji, symbols and mathematics)
remain visible in the inventory; they are not silently discarded just because
they are also useful as fallback faces.

The catalog must not stop at these bundled assets. When additional font files
are added to the repository, their metadata, source path, face index and
licensing/provenance record must be added to the manifest and image packaging
together. When the system is running on Fedora, the installed-font integration
must also enumerate user-installed and system-installed families through the
system font catalog. Settings will present the complete resolved inventory,
not only the current seven bundled files.

A family becomes selectable only when its installed font data can be loaded
and validated by the catalog. The picker must distinguish available families
from unavailable or malformed files, and must never expose arbitrary file
paths as font preferences.

## Image integration

`tools/iso/fedora/post_bootstrap.sh` excludes Fedora font-payload RPMs before KIWI resolves the image package set and refuses to continue if bootstrap already installed a matching font package. `tools/iso/fedora/config.sh` repeats the installed-package audit as a final fail-closed check, verifies the seven repository font binaries against their Git blob object IDs recorded in `GIT-BLOBSUMS`, then installs those exact files into `/usr/share/fonts/aureaos`, installs their upstream notices, registers AureaOS Fontconfig preferences and refreshes the font cache. No Fedora font RPM is removed as a cleanup strategy. Fedora supplies fontconfig/FreeType infrastructure only; it must not supply a competing Google Noto font payload.

## Structure

- `source/google-fonts/` — retained Noto families and upstream notices.
- `source/adobe/` — retained Source Code Pro files and upstream notice.
- `generated/` — reserved for reproducible subsets or future generated runtime packages.

## Design and maintenance rules

- Keep source font binaries and their upstream licenses together and unchanged.
- Pin the upstream release/source revision in `SOURCES.md` and record each exact binary's Git blob object ID in `GIT-BLOBSUMS`.
- Do not silently substitute Fedora RPM font payloads for the repository-managed files.
- Update the repository source assets and this documentation together when the selected stack changes.
- Keep the current sans-serif candidate and monospaced family aligned with typography tokens, while treating the final system font decision as open.
- Ship Noto Color Emoji from the repository source tree; do not delegate the bundled emoji fallback to Fedora packages.
- Validate glyph coverage, readability and scaling before changing the stack.
- A future original AureaOS type family may be considered separately; it is not a prerequisite for the current desktop.
