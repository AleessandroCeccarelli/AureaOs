<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Asset Tooling

This directory contains build-time utilities for validating and generating selected AureaOS visual resources. It does not own the editable artwork; canonical source files live under `Aurea-Design/`.

## Responsibilities

- **Cursor pipeline:** `validate_cursors.py`, `build_cursor_theme.py` and the focused cursor parsing/rasterization modules validate the cursor manifest and produce Xcursor themes from the canonical SVG masters.
- **Artwork renderers:** the `render-*.sh` scripts create selected runtime-ready assets for the Launcher, Terminal, context menus, locale flags, settings symbols, Trash and window chrome.
- **Image conversion:** `png_to_rgba.py` converts supported source artwork into compact RGBA payloads used by the desktop.
- **Application icon bundles:** `validate_aurea_icons.py` validates AAIB source manifests; `build_aurea_icon_bundles.py` creates normalized per-application SVG/metadata bundles.
- **Shared cursor helpers:** `cursor_manifest.py`, `cursor_svg.py`, `cursor_rasterizer.py` and `xcursor_config.py` keep parsing, SVG inspection, rasterization and Xcursor configuration separate from the command-line entry points.

## Source and output ownership

- Editable source masters, third-party notices and design decisions belong in `Aurea-Design/`.
- Generated assets belong in the matching `generated/` directory under `Aurea-Design/`.
- Runtime installation paths are declared by the relevant Fedora image configuration; generators must not install directly into the host system.
- Never edit a generated file as if it were a source master.
- Preserve upstream filenames, licenses and provenance for third-party artwork.

## Execution rules

1. Run tools from the repository root unless a script explicitly documents another working-directory contract.
2. Resolve paths from the script location or an explicit repository root; do not rely on incidental current-directory state.
3. Keep output paths explicit and do not overwrite source masters.
4. Keep build-host rendering dependencies out of the target image unless the runtime actually needs them.
5. Keep each renderer focused on one asset family; do not create a universal script with unrelated modes.

The root `tools/README.md` defines the broader tooling layout. Individual asset collection READMEs remain authoritative for their formats, provenance and packaging details.


## AAIB application-icon validation / Validazione icone applicazione AAIB

### English

- `validate_aurea_icons.py` validates versioned Aurea Adaptive Icon Bundle source manifests and their Light/Dark SVG masters.
- Run `python3 tools/assets/validate_aurea_icons.py` from the repository root before packaging.
- The validator uses Python 3.11+ standard library only. It is a structural/security-boundary check, not a visual review or package builder.

### Italiano

- `validate_aurea_icons.py` verifica i manifesti sorgente versionati Aurea Adaptive Icon Bundle e i relativi master SVG per tema chiaro e scuro.
- Eseguire `python3 tools/assets/validate_aurea_icons.py` dalla radice del repository prima del confezionamento.
- Il validatore usa soltanto la libreria standard di Python 3.11 o successivo. È un controllo strutturale e dei confini di sicurezza, non una revisione visiva né uno strumento di creazione dei pacchetti.


## AAIB bundle generation / Generazione bundle AAIB

### English

- `build_aurea_icon_bundles.py` creates normalized, per-application AAIB directories from validated source manifests.
- Run `python3 tools/assets/build_aurea_icon_bundles.py` from the repository root.
- Output defaults to `Aurea-Design/icons/generated/applications/<desktop-id>/`.
- Existing output directories are never overwritten. Move an old bundle aside before rebuilding.
- This stage copies SVG masters and writes package metadata; it does not rasterize, install, package RPMs or configure runtime consumers.

### Italiano

- `build_aurea_icon_bundles.py` crea directory AAIB normalizzate per applicazione a partire dai manifesti sorgente validati.
- Eseguire `python3 tools/assets/build_aurea_icon_bundles.py` dalla radice del repository.
- La destinazione predefinita è `Aurea-Design/icons/generated/applications/<desktop-id>/`.
- Le directory già esistenti non vengono sovrascritte. Spostare il vecchio bundle prima di rigenerarlo.
- Questa fase copia i master SVG e scrive i metadati del pacchetto; non esegue rasterizzazione, installazione, creazione di RPM o configurazione dei consumer runtime.
