<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# AureaOS Iconography Specification

## Purpose

Define one predictable icon system across the desktop, Launcher, Dock, panels, menus and applications. Application identity is expressed by the application's own recognizable symbol—never by a system-imposed geometric container. The visual discipline is clarity, optical balance, clean transparency and consistent sizing.

This is a system priority, not an optional app-design preference. The authoritative runtime contract is [Icon Presentation Contract](../../docs/human-interfaces/ICON-PRESENTATION-CONTRACT.md), exposed by `aurea_desktop_api::icons` and owned at runtime by Human Interfaces.

## 1. Two distinct icon families

### Application identity marks

- One canonical standalone symbol identity per application, delivered through authored Light and Dark artwork variants when needed for contrast.
- **The visible icon is only the symbol itself.** No square, rounded square, circle, badge-shaped backing, tile, frame, plate, enclosing silhouette or other decorative container may be added around it.
- The artwork is delivered on a transparent canvas. Transparency is not a visible background shape.
- Preserve the symbol's authentic silhouette and internal design. Do not simplify it into a generic geometric tile or wrap it in another shape.
- Examples: Firefox is represented by its fox mark alone; Thunderbird by its bird mark alone. AureaOS applications follow exactly the same rule and use only their own distinctive product symbol.
- A circle, square or other enclosing background that has been used as an app-icon backing is not part of the approved identity mark. In particular, Aurea Terminal's current black circular backing must not be treated as an exception: its identity artwork must resolve to the terminal symbol alone.
- Application names and labels are rendered by the surface, never baked into the symbol.
- The same source identity is reused across surfaces; do not redraw a different logo for the Dock, Launcher or desktop.
- No OS surface may automatically apply a mask, clipping path, background fill, rounded-corner treatment or app-tile template to an application mark.

### Interface glyphs

- Functional actions and state indicators use the Fluent UI System Icons family.
- Glyphs are not application logos. Do not use a generic glyph as a substitute for an app's identity.
- Within one control family, keep optical size, stroke weight, detail density and alignment consistent.
- Optical corrections are allowed: mathematically identical bounding boxes are not a goal if they make symbols look uneven.

## 2. Canonical geometry and density

- SVG masters use a 1024 × 1024 viewBox and a shared 64 × 64 logical reference canvas.
- Keep the mark optically centered. Use the same alignment convention and reference baseline across the application family.
- The visible artwork need not fill every pixel of the canvas. Preserve intentional negative space and compensate for optical weight rather than stretching artwork to identical bounds.
- Approved raster densities for the 64-unit reference canvas are 64, 96, 128 and 192 pixels (1x, 1.5x, 2x and 3x).
- Raster density changes sampling resolution only. It must not change the layout footprint, spacing, hit target or label position.
- Prefer vector masters as the source of truth. Generated raster assets are build outputs and must be reproducible.
- The canvas remains fully transparent outside the symbol; renderers must preserve its alpha channel and must not paint an icon background.

## 3. Contextual sizing

There is no single physical size for every icon in the OS. Consistency is enforced within each surface; size changes between surfaces are intentional and semantic.

| Surface / role | Rule |
|---|---|
| Application identity reference | 64 logical units; canonical source canvas |
| Launcher | One shared icon slot and label spacing for every app; scale the mark uniformly |
| Desktop | One shared icon slot, label width and row/grid spacing for peer items |
| Dock | One configurable base size for all app marks; optional pointer magnification is a visual scale, not a layout reflow |
| Toolbar / compact controls | Use interface-glyph tokens, not the application-mark size |
| Menus and status indicators | Use one glyph size per control row and align to a shared centerline |

The exact Dock and Launcher dimensions belong to their layout components and user preferences. Do not hard-code them into the artwork or silently change them while revising an SVG.

## 4. Interface-glyph size tokens

The canonical CSS token file defines the initial semantic scale:

- compact: 16 px
- standard: 20 px
- prominent: 24 px
- large: 32 px

A component must choose a semantic role, not invent a nearby private size. A native compositor component that cannot consume CSS variables must use an equivalent shared Human Interfaces token source; it must not establish a competing palette of magic numbers.

## 5. Optical quality and legibility

- Design for the smallest supported presentation first, then verify larger sizes.
- Avoid hairlines, tiny cut-outs and excessive internal detail that disappear after rasterization.
- Keep perceived visual weight consistent across the app family; equal geometric area is not equal optical weight.
- Maintain clear contrast in both Light and Dark appearances. Provide separately authored, approved Light and Dark SVG variants when a single artwork cannot remain legible on both surfaces. Preserve the same silhouette, proportions and optical bounds; do not globally invert, tint or recolor brand artwork automatically.
- Optional high-contrast variants must be separately authored and approved. If absent, retain the approved regular variant for that scheme rather than synthesizing a recolored logo.
- Keep transparent margins intentional and consistent. Do not crop marks differently per surface.
- Labels, badges and notification counts remain separate UI elements; they must never become part of the application symbol or its backing.

## 6. Dock behavior

- All peer app marks share one base size and baseline.
- Pointer magnification, when enabled, scales the rendered mark around its visual center and must not change the Dock's persistent item spacing or hit-target geometry.
- The base size and magnification are user-facing preferences; the artwork source is not modified to implement either.
- Reduced motion must suppress or simplify magnification animation without removing access to the application.
- Dock hover, selection and running-state indicators belong to the Dock surface, outside the transparent icon artwork. They must not be drawn as a tile behind or around the app mark.

## 7. Source, generated assets and ownership

- Editable SVG masters live in `icons/source/`.
- Generated raster outputs and manifests live in `icons/generated/`.
- The design-system token file `design-system/tokens/index.css` is the canonical CSS token source.
- Do not duplicate CSS token values in theme wrappers or component-local styles.
- Native Rust/compositor consumers must map to the same semantic contract through a shared Human Interfaces API or generated constants before claiming full runtime adoption.
- Legacy complete-tile artwork may remain in the repository for history/compatibility, but it is deprecated and must never be selected by new application surfaces or regenerated into active runtime packages.

## 8. Acceptance checklist

- [ ] App identity uses only the canonical symbol, with a fully transparent canvas.
- [ ] No square, circle, rounded-square, tile, frame, backing plate, mask or other container is added by artwork or renderer.
- [ ] Mark is centered and optically balanced on the 64-unit reference canvas.
- [ ] Launcher, desktop and Dock use consistent peer sizing within each surface.
- [ ] Glyphs use the interface-glyph family and semantic size tokens.
- [ ] 1x, 1.5x, 2x and 3x outputs preserve the same logical footprint and alpha transparency.
- [ ] Light and Dark variants preserve the same symbol identity and remain legible without adding a background shape.
- [ ] Theme selection is performed centrally by Human Interfaces, not by each application.
- [ ] Small-size legibility and transparent edges are inspected.
- [ ] Generated outputs are reproducible from the committed SVG master.

This specification defines the design contract. It does not claim that every existing application asset or every native compositor surface has already been migrated or visually validated.
\n\n## 9. Adaptive bundle format\n\nThe application asset packaging format is [Aurea Adaptive Icon Bundle (AAIB)](../../docs/human-interfaces/AUREA-ICON-FORMAT.md). SVG remains the canonical artwork format; AAIB adds a versioned TOML manifest and theme-variant metadata while preserving Freedesktop Desktop Entry and `hicolor` compatibility.\n