<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Human Interfaces — Asset Register

This register is the collection-level index for visual and audio material owned or retained by AureaOS. It complements, but does not replace, upstream license files, per-asset metadata, build manifests or package-level notices.

## Reading the status

- **Documented** means the collection README records its intended origin, format or license.
- **Source retained** means editable or upstream source files are present in the repository.
- **Generated** means derived outputs are present or have a documented generation path; it does not imply they are current or validated.
- **Runtime integrated** means a consumer or packaging path is documented. It does not imply complete visual acceptance on hardware.
- **Pending** means the specific evidence or review listed below is still required.

Counts below are repository inventory counts or counts already documented by the owning collection. They are not a cryptographic manifest and do not certify every individual file.

## Collection register

| Collection | Canonical location | Origin and license | Inventory / role | Traceability and quality status |
|---|---|---|---|---|
| Brand identity | `brand/` | AureaOS presentation material; GPL-3.0-or-later unless a file states otherwise | Identity references, AureaOS mark raster and social preview | **Pending:** canonical vector masters, per-image creation records, approved variants, clear-space and trademark guidance. Existing raster references are not canonical logo masters. |
| Application and system icons | `icons/source/` | Original AureaOS artwork; GPL-3.0-or-later, with collection-specific notices for retained third-party folder artwork | Application symbols, launcher/system artwork, legacy marks and Fides folder family | Source collection and design contract documented. **Pending:** per-master provenance/authoring record, export reproducibility and optical/contrast review. Legacy artwork must not be silently repurposed. |
| Fluent UI symbols | `symbols/source/fluent-ui/` | Microsoft Fluent UI System Icons; MIT; upstream license retained beside sources | 90 concepts / 180 SVG variants as documented by the symbol collection | **Documented:** upstream project and license. **Pending:** pin exact upstream revision and maintain a file-level source-to-semantic-catalog mapping; runtime catalog coverage is documented as 89 concepts. |
| Locale flags | `flags/source/` | flag-icons; MIT; upstream license retained at `source/LICENSE` | 13 SVG source flags; 12 active locale entries, with Brazil retained but unmapped | **Documented:** upstream collection and license. **Pending:** record exact upstream revision and verify the active locale table against the runtime catalog. Flags are hints, not language identifiers. |
| Cursors | `cursors/source/` | Original AureaOS SVG artwork; GPL-3.0-or-later under `cursors/LICENSE.md` | 26 roles / 52 light-dark SVG masters | Manifest and generation pipeline documented; generated Xcursor themes are part of the Fedora image path. **Pending:** per-master visual review, hotspot/scaling/animation acceptance on physical hardware. |
| Fonts | `fonts/source/` | Noto families and Adobe Source Code Pro; SIL Open Font License 1.1; notices retained beside families | Five families / seven font files: Noto Sans, Noto Color Emoji, Noto Sans Math, Noto Sans Symbols 2 and Source Code Pro | **Documented:** family-level origin and notices. **Pending:** pin exact upstream versions/commits, record hashes, complete color-emoji rendering and broad glyph/fallback validation. |
| Emoji source data | `../assets/emoji/data/` | Unicode Emoji 18.0 and CLDR 49.1; Unicode License V3 notice retained at `../assets/emoji/licenses/UNICODE-LICENSE.txt` | Five Unicode emoji property/sequence files plus English and Italian CLDR annotations; exact repository commits and SHA-256 digests in `../assets/emoji/metadata/source-manifest.toml` | **Source retained and pinned:** offline input set and license notice are present. **Pending:** regenerate the full catalog, validate sequence/category/annotation coverage, and complete color-emoji rendering and picker integration. |
| Wallpapers | `resources/wallpapers/` | Eight AI-assisted AureaOS concepts; collection README states no third-party photographs were incorporated; GPL-3.0-or-later project policy | Two abstract compositions and six Rome-inspired scenes | **Documented:** generation method at collection level and JPEG format. **Pending:** per-image prompt/creation date/derivative record where available, dimensions, quality, focal points and multi-display crop review. Do not describe them as photographs. |
| Illustrations | `resources/illustrations/` | Documented as original AureaOS SVG illustrations; GPL-3.0-or-later | Four SVG illustrations | **Pending:** per-file authoring/generation method, dimensions, accessibility review and usage mapping. |
| Sounds | `resources/sounds/` | Original procedural sources, with a retained approved-library license record where applicable | 16 source effects and a review preview, as documented by the design roadmap | **Pending:** source-to-export mapping, exact generator/settings, event manifest, output format conversion and listening review. Do not treat previews as runtime event assets. |
| Textures and themes | `resources/textures/`, `themes/`, `design-system/tokens/` | Original AureaOS CSS; GPL-3.0-or-later | Theme-aware surface treatments and light/dark compatibility entry points | Canonical tokens live only in `design-system/tokens/index.css`. **Pending:** keep aliases delegating to canonical tokens and complete contrast/reduced-transparency review. |
| Prototypes and previews | `prototypes/`, `previews/` | AureaOS exploratory material; GPL-3.0-or-later unless otherwise stated | Two HTML desktop prototypes and one concept image; preview directories reserved | **Documented:** prototypes are not production UI and simulated actions are not functional. **Pending:** reconcile visual decisions with canonical specifications; identify any embedded third-party material individually. |
| Unclassified external image | `external-resources/87126BA7-D698-4610-9AAC-00510AE16E32.png` | **Unknown from repository documentation** | One retained PNG (2,155,498 bytes) with an opaque UUID filename | **Unresolved / do not package:** no creator, source URL, license, purpose or modification record is documented. Preserve it in place pending identification; do not treat the folder as empty or the image as approved. |

## Required metadata for new assets

Before adding an asset, record the following in its owning collection README or a machine-readable manifest when the collection is large:

1. Stable asset ID and repository-relative path.
2. Creator, copyright holder or upstream project; distinguish known facts from unknowns.
3. Exact source URL and immutable release, commit or download date where available.
4. Applicable license identifier and the retained license/NOTICE file.
5. Original format, dimensions, color space and relevant technical properties.
6. Whether it is an editable source, imported source, preview, derivative or runtime-generated output.
7. Modification history, conversion command/tool and generator version where applicable.
8. Intended product use, accessibility considerations and owning runtime/package component.
9. Review state and the evidence still required before shipping.

For binary assets, add a SHA-256 digest to the collection manifest when practical. A digest establishes file identity, not ownership, authenticity or license permission.

## Review sequence

1. Resolve the unclassified external PNG and any other asset with incomplete provenance.
2. Pin upstream revisions and verify notices for Fluent UI, flag-icons and each font family.
3. Inventory all source SVGs for embedded raster data, external references, scripts, event handlers, unexpected filters and malformed geometry; preserve upstream files unchanged.
4. Record image/audio dimensions, encoding, color profiles and source-to-generated relationships.
5. Confirm generated outputs are reproducible and remain separate from editable masters.
6. Review visual quality, contrast, scaling, localization, reduced motion/transparency and accessibility.
7. Confirm the runtime owner and packaging path before marking an asset integrated.

## Scope and limitations

This is a repository-level maintenance register, not a legal opinion, a complete SPDX bill of materials, or proof that every asset has passed technical or visual validation. Do not infer missing provenance from a filename, visual appearance, directory name or project-wide license. When evidence is unavailable, record the gap and keep the asset out of release packaging until resolved.
