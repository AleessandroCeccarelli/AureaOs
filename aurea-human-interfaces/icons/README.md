<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# AureaOS Icon Library

Owns original AureaOS application, system, launcher and Fides folder artwork. Editable source masters remain canonical; generated exports are produced by the Fedora Live build and packaged separately from those masters.

## Structure
- source/system/ — launcher, system identity and desktop system artwork.
- source/applications/ — first-party application icon masters.
- source/folders/ — original Fides folder/location artwork, including approved v5.
- generated/ — reserved for validated exports and runtime packages.
- FOLDER-ICON-SPEC.md — folder artwork contract.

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
First-party application identity uses symbols only: no square tiles, rounded-square containers, framed app cards or decorative plates. Every application symbol occupies the exact same 64 × 64 logical-pixel box, centered and aligned on a shared baseline. HiDPI outputs use 64, 96, 128 or 192 physical-pixel raster variants for 1x, 1.5x, 2x or 3x scale; raster resolution must never change the rendered logical size. Each application owns one distinctive standalone mark, optically balanced and legible at launcher, dock and compact toolbar sizes. A mark may include its own intentional geometry (for example Aurea Terminal's black circle), but it must not be wrapped in an additional square container. Keep editable masters in source/; place generated sizes and runtime packages in generated/. Existing complete-tile masters are legacy artwork and must not be selected by new UI code. Apply this contract consistently as each application's artwork is next revised.

## Production boundary
SVG masters do not imply validated exports, packaging or runtime loading. Validate optical alignment, scaling, contrast, transparent exports and target-shell rendering before release. Do not modify preserved legacy artwork as part of unrelated icon work.




## Desktop Trash RGBA8 export
The six approved SVG masters remain canonical. `tools/assets/render-trash-icons.sh` uses the existing `rsvg-convert` host tool and `tools/assets/png_to_rgba.py` (Python standard library only) to generate tightly packed RGBA8 assets at 64, 96, 128 and 192 pixels. These correspond to 1x through 3x output scale for a 64-logical-pixel icon. The Fedora KIWI `config.sh` hook now runs this export during ISO construction and installs the 24 RGBA8 outputs under `/usr/share/aureaos/human-interfaces/icons/generated/trash/`. The compositor resolves these textures for the native Trash item. No runtime SVG or PNG decoder is introduced. Physical visual validation remains pending.


## Desktop context-menu artwork

- Canonical masters: source/system/context-menu/light.svg and source/system/context-menu/dark.svg.
- The SVG masters contain only theme-aware surfaces, separators and symbols. Localized menu labels are rendered at runtime by the compositor from the shared Human Interfaces message catalog.
- Export: bash tools/assets/render-context-menu.sh; generated outputs belong in generated/context-menu/.
- The 256 × 256 premultiplied RGBA8 canvas contains a 248 × 160 visible menu panel at its top-left. The transparent remainder allows reuse of the existing bounded square artwork upload contract.
- The compositor resolves these generated RGBA files from the Human Interfaces asset root, caches the selected theme texture and draws the menu after Wayland surfaces but before the pointer. It renders localized labels in a separate transparent overlay; changing locale invalidates the overlay without rebuilding the base artwork. The Fedora Live build generates and stages the assets; physical visual validation remains pending.


## Aurea Terminal runtime artwork export

The approved black circular application tile and its matching transparent prompt symbol remain the canonical SVG masters in `source/applications/`. `tools/assets/render-aurea-terminal-icon.sh` exports tile variants at 96, 128, 192 and 256 px and compact symbol variants at 24, 36, 48 and 72 px as bounded premultiplied RGBA8. The Fedora Live image generates and installs these assets under `/usr/share/aureaos/human-interfaces/icons/generated/applications/`. The compositor now has density-aware descriptors for both variants. This does not yet register an application entry or make it launchable from the Launcher; that integration follows the terminal window/session lifecycle.
