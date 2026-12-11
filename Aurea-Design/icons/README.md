<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# AureaOS Icon Library

Owns original AureaOS application, system, launcher and Fides folder artwork. Editable source masters remain canonical; generated exports are produced by the Fedora Live build and packaged separately from those masters.

## Structure
- source/system/ — launcher, system identity and desktop system artwork.
- source/applications/ — first-party application icon masters.
- source/folders/ — original Fides folder/location artwork, including approved v5.
- generated/ — reserved for validated exports and runtime packages.
- FOLDER-ICON-SPEC.md — folder artwork contract.
- ICONOGRAPHY-SPEC.md — shared application-mark and interface-glyph contract.

## Current inventory

### Launcher and system artwork
- source/system/aureaos-launcher-symbol.svg — standalone AureaOS launcher mark.
- source/system/trash/ — six transparent desktop Trash states: empty, half-full and full for Light and Dark themes. The artwork depicts an open, softly frosted translucent white wastebasket; its interior and contents remain gently visible through the body.
- aureaos-icon.svg and aureaos-symbol.svg — preserved legacy AureaOS emblem artwork; do not silently replace these with launcher variants.
- aurea-ai-orb.svg, file-manager.svg and wallet.svg — retained legacy/system artwork; their future relationship to the application icon library must be reviewed separately.

### First-party application artwork
| Application | Canonical symbol |
|---|---|
| Quaero | quaero-symbol.svg |
| Fides | fides-symbol.svg |
| Aurea Wallet | aurea-wallet-symbol.svg |
| Aurea Store | aurea-store-symbol.svg |
| Aurea Time | aurea-time-symbol.svg |
| Aurea Terminal | aurea-terminal-symbol.svg |

Aurea Update is not a standalone application: update management belongs in Settings. Its previously created icon files are retained but are not part of the approved standalone application inventory.

### Folder artwork
Folder family v5 contains 14 semantic locations, light and dark variants, open/drop states and an SVG sprite. Fides application identity remains separate from folder/location artwork.

## Shared visual contract
First-party application identity is **only the application's own symbol**, rendered on a fully transparent canvas. No square, circle, rounded square, badge, tile, frame, plate, enclosing silhouette, renderer mask or decorative background may be added. The symbol's authentic silhouette is the complete icon; Firefox's fox and Thunderbird's bird are representative examples. The same rule applies to every AureaOS application. The Aurea Terminal symbol now has a Light black-glyph variant and a Dark white-glyph variant; both contain only the prompt symbol on transparency. Its old circular artwork is legacy and must not be used. Each master uses a shared 1024 × 1024 viewBox and a 64 × 64 logical reference canvas; visual bounds may differ slightly when optical balance requires it. The same source mark scales as a unit for each surface; each surface defines its own target size, while marks remain consistent within that surface. HiDPI raster variants at 64, 96, 128 and 192 pixels represent 1x, 1.5x, 2x and 3x of the 64-unit reference canvas and never change logical layout size. Interface glyphs are a separate family with their own size and stroke tokens. Keep editable masters in source/ and generated exports in generated/. Existing complete-tile masters are deprecated legacy artwork and must not be selected by new UI code or included in active runtime packages. See ICONOGRAPHY-SPEC.md for the full contract.

## Production boundary
SVG masters do not imply validated exports, packaging or runtime loading. Validate optical alignment, scaling, contrast, transparent exports and target-shell rendering before release. Do not modify preserved legacy artwork as part of unrelated icon work.




## Desktop Trash RGBA8 export
The six approved SVG masters remain canonical. `tools/assets/render-trash-icons.sh` uses the existing `rsvg-convert` host tool and `tools/assets/png_to_rgba.py` (Python standard library only) to generate tightly packed RGBA8 assets at 64, 96, 128 and 192 pixels. These correspond to 1x through 3x output scale for a 64-logical-pixel icon. The Fedora KIWI `config.sh` hook now runs this export during ISO construction and installs the 24 RGBA8 outputs under `/usr/share/aureaos/human-interfaces/icons/generated/trash/`. The compositor resolves these textures for the native Trash item. No runtime SVG or PNG decoder is introduced. Physical visual validation of the Trash artwork itself, across themes and target display scales, remains pending; the December Lenovo desktop observation does not certify this individual asset.


## Desktop context-menu artwork

- Canonical masters: source/system/context-menu/light.svg and source/system/context-menu/dark.svg.
- The SVG masters contain only theme-aware surfaces, separators and symbols. Localized menu labels are rendered at runtime by the compositor from the shared Human Interfaces message catalog.
- Export: bash tools/assets/render-context-menu.sh; generated outputs belong in generated/context-menu/.
- The 256 × 256 premultiplied RGBA8 canvas contains a 248 × 160 visible menu panel at its top-left. The transparent remainder allows reuse of the existing bounded square artwork upload contract.
- The compositor resolves these generated RGBA files from the Human Interfaces asset root, caches the selected theme texture and draws the menu after Wayland surfaces but before the pointer. It renders localized labels in a separate transparent overlay; changing locale invalidates the overlay without rebuilding the base artwork. The Fedora Live build generates and stages the assets. The contextual menu was visible during the 7–8 December Lenovo desktop session, but its entries were not operational and the user requested visual refinement. Full visual and interaction acceptance across themes, scales and hardware remains pending.


## Aurea Terminal runtime artwork export

Aurea Terminal now has two approved standalone SVG variants: `aurea-terminal-symbol.svg` (Light, black prompt) and `aurea-terminal-symbol-dark.svg` (Dark, white prompt). Both use transparent canvases and identical geometry; the old circular artwork is deprecated. `tools/assets/render-aurea-terminal-icon.sh` exports both variants at 64, 96, 128 and 192 px as RGBA8 runtime textures. The Fedora Live image installs both sets under `/usr/share/aureaos/human-interfaces/icons/generated/applications/`, and the compositor's Terminal asset descriptor selects the matching theme filename. This does not yet register a Desktop Entry or make Terminal launchable from the Launcher; that integration follows the terminal window/session lifecycle.
\n\n## Adaptive application icon format\n\nApplication icon bundles use the versioned Aurea Adaptive Icon Bundle (AAIB) metadata contract. It keeps SVG as the canonical Linux-friendly artwork format, standard reverse-DNS Desktop Entry IDs and the Freedesktop `hicolor` fallback, while Human Interfaces selects authored Light/Dark variants. See [Aurea Adaptive Icon Bundle](../../docs/human-interfaces/AUREA-ICON-FORMAT.md).\n