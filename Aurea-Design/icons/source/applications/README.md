<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# First-Party Application Icon Sources

Original AureaOS application icon masters live here. Keep one focused source file per variant and application; document viewBox, export sizes, theme behavior and provenance.

## Variant contract

Each approved first-party application has one canonical standalone identity mark: `<application>-symbol.svg`. New UI surfaces use this symbol, not a pre-composed tile. Existing `<application>-icon.svg` files are retained as legacy/source artwork until each app's assets are reviewed; they are not the default runtime choice. A symbol may contain its own intentional silhouette (such as Aurea Terminal's black circle), but no additional square tile or frame. Keep the mark's identity, proportions and color treatment consistent across surfaces. Do not substitute generic Fluent glyphs for application identities; Fluent UI System Icons remain the separate system/interface-glyph family.

## Approved application inventory

### Quaero

- `quaero-icon.svg` — complete white rounded-square tile with layered translucent blue surfaces and a glossy cyan/blue magnifying glass.
- `quaero-symbol.svg` — matching magnifying-glass artwork on a transparent canvas.
- Both masters use a 1024 × 1024 viewBox and are self-contained SVGs without external image dependencies.

### Fides

- `fides-icon.svg` — complete white rounded-square tile with a glossy dimensional blue/cyan folder and layered document sheets.
- `fides-symbol.svg` — matching folder-and-documents artwork on a transparent canvas.
- Both masters use a 1024 × 1024 viewBox and are self-contained SVGs without external image dependencies.
- Keep this application identity separate from the Fides folder/location icon family in `source/folders/`.

### Aurea Wallet

- `aurea-wallet-icon.svg` — complete white rounded-square tile with the canonical deep-blue shield, layered silver/cyan bevels and dark luminous keyhole.
- `aurea-wallet-symbol.svg` — matching shield-and-keyhole artwork on a transparent canvas.
- Both masters use a 1024 × 1024 viewBox and are self-contained SVGs without external image dependencies.

### Aurea Store

- `aurea-store-icon.svg` — complete white rounded-square tile with layered blue/cyan surfaces and a glossy dimensional shopping bag.
- `aurea-store-symbol.svg` — matching shopping-bag artwork on a transparent canvas.
- Both masters use a 1024 × 1024 viewBox and are self-contained SVGs without external image dependencies.

### Aurea Time

- `aurea-time-icon.svg` — complete white rounded-square tile with two sculpted metallic blue/cyan arrows chasing each other around layered version plates.
- `aurea-time-symbol.svg` — matching circular-arrow and version-layer artwork on a transparent canvas.
- Both masters use a 1024 × 1024 viewBox and are self-contained SVGs without external image dependencies.

### Aurea Terminal

- `aurea-terminal-icon.svg` — solid black circular tile with the classic white terminal prompt chevron and underscore, without an outer border or decorative frame.
- `aurea-terminal-symbol.svg` — canonical black circular mark with a white prompt chevron and underscore, on a transparent canvas.
- Both masters use a 1024 × 1024 viewBox and are self-contained SVGs without external image dependencies.
- The monochrome black-and-white identity is intentionally distinct from the dimensional blue/cyan treatment used by the other application icons.

## Retained but not an approved standalone application

Aurea Update is a system update function exposed through Settings, not a separate application in the current product direction. The existing `aurea-update-icon.svg` and `aurea-update-symbol.svg` files are retained pending a separate decision about whether either asset has a valid in-Settings use. Do not list Aurea Update as a launcher application or create a separate app entry from these files.

## Shared artwork direction

Application identity is symbol-first and surface-independent. Do not force all applications into one illustration style or add a shared tile: preserve each app's recognizable mark while enforcing common canvas, optical balance, alignment and density rules. New/revised marks must remain legible at their smallest intended size and use the shared contract in `../ICONOGRAPHY-SPEC.md`.

## Source and runtime rules

- Keep SVG masters self-contained and free of external image dependencies.
- Preserve the canonical standalone symbol when revising an application mark; update retained legacy tile artwork only when explicitly required.
- Do not treat a raster preview as an editable SVG master.
- Generated sizes and runtime packages belong in `../generated/`, not beside the source masters.
- A source SVG is not evidence of installed or visually validated runtime integration.

All original artwork is GPL-3.0-or-later unless a file-specific notice says otherwise.
