<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Wallpaper Collection

Canonical source location for the AureaOS desktop wallpaper collection.

## Official AureaOS Roma default

**Selected default artwork:** `AureaOS-Roma-Desktop-3840x2160.jpg`

**Repository path:** `Aurea-Design/resources/wallpapers/AureaOS-Roma-Desktop-3840x2160.jpg`

**Clean companion artwork:** `AureaOS-Roma-Clean-3840x2160.jpg`

**Repository path:** `Aurea-Design/resources/wallpapers/AureaOS-Roma-Clean-3840x2160.jpg`

Both assets are 3840 × 2160 JPEG images (16:9). The wordmark version is the selected AureaOS desktop default. The clean version is retained for lock-screen compositions, presentations and other surfaces where the wordmark should not be repeated.

The default artwork selection is now authoritative for product and design documentation. Runtime activation is a separate integration task: the native wallpaper service must resolve the packaged default asset and publish it through the compositor's wallpaper rendering path. Do not claim that the wallpaper is visible in the running desktop until that path is implemented and hardware-verified.

The artwork does not define the interface palette. Windows, panels, controls and shell surfaces continue to use shared semantic design tokens.

## Collection policy

- Keep both Roma assets unchanged as canonical source artwork.
- Preserve the clean companion; do not derive it by cropping or erasing the wordmark from the default.
- Keep alternate wallpaper artwork available without changing the selected default implicitly.
- Record provenance and licensing for every new asset.
- Prefer 16:9 3840 × 2160 masters; future multi-display variants may use separately documented aspect ratios.
