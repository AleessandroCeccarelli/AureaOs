<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Documentation Maintenance and Source-of-Truth Policy

**Status:** active maintenance policy  
**Reviewed:** 11 December 2026  
**Repository:** `AleessandroCeccarelli/AureaOs`

## Purpose

AureaOS documentation is part of the engineering system. Product direction, architecture, implementation status, operational procedures and user guides must describe the same project without turning historical notes into current requirements.

The repository currently contains documentation across the root, `docs/`, component directories, Human Interfaces assets, build tooling, diagnostics and licensing. A repository-tree inventory on 10 December 2026 found 189 Markdown, reStructuredText or text files. This is a file inventory, not a claim that every file has been fully reviewed or translated.

## Source-of-truth hierarchy

When two documents disagree, resolve the disagreement in this order:

1. **Current source code and machine-readable configuration** define what is actually implemented and configured.
2. **Focused architecture specifications** define approved technical boundaries, security requirements and ownership.
3. **Product specifications** define intended user experience and distinguish requirements from implementation.
4. **Roadmaps and application catalogs** summarize current status and priorities; they must link to the authoritative implementation/specification.
5. **README files and introductory documents** summarize the project and must not invent a separate status.
6. **Dated diaries, handoff notes and historical checkpoints** preserve what was true at a specific time. They do not override current specifications or later evidence.

A source-code implementation does not automatically make a feature integrated, user-visible, tested or release-ready.

## Required status vocabulary

Use these terms consistently:

- **Proposed:** an idea under consideration; no approved commitment.
- **Planned:** approved product direction, not implemented.
- **Specified:** behavior and boundaries are documented.
- **Implemented:** code exists for the described responsibility.
- **Integrated:** the real caller/provider/UI path is connected end to end.
- **Verified:** the stated test or runtime scenario was actually executed and its result recorded.
- **Release-ready:** required integration, security, accessibility, regression, image and hardware gates for the stated release scope have passed.

For each important feature, state the level reached. Avoid ambiguous phrases such as “available”, “supported” or “complete” without saying whether they refer to source, integration or verified runtime behavior.

## Current project facts to keep aligned

- **Product:** AureaOS Roma 1.0, Fedora Linux 45, x86_64.
- **Graphics:** Wayland-only; AureaOS-owned compositor and rendering services are being reconstructed around Fedora/Mesa, EGL/GLES, GBM and DRM/KMS. Do not reintroduce Vulkan, Pixman/software fallback, X11 or XWayland as current choices.
- **System boundary:** Fedora provides kernel, firmware, drivers, Mesa and established system services. AureaOS owns its desktop experience, Shell, compositor policy, Human Interfaces, shared APIs and first-party applications.
- **Desktop milestone:** the desktop was observed running on the Lenovo during the 7–8 December 2026 session without reported flicker. The Launcher opened from keyboard entry points and the Super key worked. Context-menu entries were visible but not operational; touchpad single-tap behavior, Launcher visual/interaction work, Dock completion and real-window tiling validation remain open. This observation does not certify every image revision, hardware configuration or release gate.
- **Aurea Terminal:** development continues directly on `main` under the single-branch project policy. Backend (PTY/session, screen, scrollback, selection/export, search, completion, tabs, preferences, semantic commands/shortcuts) and a native Wayland application (themed chrome, tabs, menus, command palette, find, preferences panel, HiDPI, links, prompt navigation, cursor styles, long-command notification hook) are implemented and unit-tested in a development sandbox. The Terminal is only a client of the system Clipboard (standard Wayland path). Not complete and not to be described as such: menu publication to the Shell, localization of labels, persistent preferences, appearance and notification providers connected by the host, and any verification on a real AureaOS session or hardware.
- **Notifications:** `aurea-notifications` is an in-process service core behind the shared `NotificationProvider` contract; transport, Shell presentation and durable history are not implemented.
- **Branch policy:** `main` is the only working branch. Do not create or use feature, temporary, development, release or hotfix branches; all repository changes are made directly on `main`.
- **Validation:** CI, compilation, tests, KIWI image creation, structural ISO validation, QEMU boot and physical hardware operation are distinct evidence levels. Record exact commit and artifact identity where applicable.
- **Testing cadence:** while an agreed implementation block is still being completed, avoid repeated partial test runs at every small code change. Run the planned grouped validation after the block is complete. Never claim tests were run when they were not.

## Document ownership and update rules

| Document family | Owns | Must not become |
|---|---|---|
| Root README, Vision, Philosophy, Product Experience | Project introduction, principles and high-level product promise | Detailed implementation logs |
| `docs/architecture/` | Technical boundaries, lifecycle, APIs, security and system ownership | A speculative feature wish list |
| `docs/product/` | User-facing behavior and product policy | Proof that code exists |
| `docs/product/APPLICATION-CATALOG.md` | Inventory and implementation level of named apps/services | A second architecture specification |
| `ROADMAP.md` and `docs/it/ROADMAP.md` | Current priorities and concise status | A copy of every commit message |
| `docs/apps/<app>/` | App purpose, design, functions, usage and app-specific limitations | Backend-only documentation presented as a finished user manual |
| Component `README.md` files | Module responsibility, API boundaries and usage by other components | Product-level claims beyond that crate |
| `docs/development/` and `tools/` | Reproducible procedures and contributor workflows | Unverified claims that a procedure succeeded |
| `docs/it/` | Italian counterparts of the maintained English documents | A translation that silently changes technical decisions |
| Dated diaries and handoff notes | Historical observations, decisions and exact checkpoints | The current source of truth |

When a feature changes, update the smallest authoritative document first, then its relevant catalog/roadmap summary and language counterpart. Root summaries should be changed only when their claims become inaccurate.

## Historical records

Do not erase useful failure reports or earlier decisions. Instead:

1. Keep the original date and facts.
2. Add a clear **Historical** or **Superseded** label when a later result changes the conclusion.
3. Link to the current status/specification.
4. State exactly what later evidence supersedes the old statement—and what it does not prove.

A later desktop boot, for example, supersedes an earlier statement that no desktop had ever been displayed on the target machine. It does not prove that a new ISO was reproducibly built, structurally validated or tested on every supported device.

## Bilingual maintenance

For every first-party application, maintain Italian and English documentation together under `docs/apps/<app-name>/`. At minimum, both versions must explain:

- Purpose and intended audience.
- How the application was designed and its relationship to AureaOS.
- Implemented functions, clearly separated from planned functions.
- How to use the available workflows.
- Keyboard shortcuts and accessibility behavior where applicable.
- Permissions, privacy and security boundaries.
- Known limitations and current validation status.

When a user-facing workflow is not implemented yet, do not invent usage instructions. Mark it as planned or under development. Keep technical terms and API identifiers identical across languages.

## Review checklist

Before publishing a documentation change, verify:

- [ ] The stated branch, commit, version, date and platform are correct.
- [ ] Fedora 45 / Wayland / native EGL-GLES decisions and reconstruction status are consistent.
- [ ] No superseded Debian, Ubuntu, Vulkan, X11 or XWayland direction is presented as current.
- [ ] Implemented, integrated, verified and planned capabilities are distinguished.
- [ ] Hardware observations identify the device and what was actually observed.
- [ ] CI/test/build/ISO claims include the exact evidence and do not overstate it.
- [ ] Links and relative paths resolve in the repository.
- [ ] English and Italian counterparts express the same technical decisions.
- [ ] Historical entries are retained but visibly marked when superseded.
- [ ] Component and app documentation does not duplicate another source of truth.

## Maintenance work in progress — 10 December 2026

The current documentation pass has updated the project overview, product experience, Vision, Philosophy, technology principles, English and Italian roadmaps, the Italian project diary, Fedora base/ISO status, rendering pipeline, desktop interaction observations, Human Interfaces status, application catalog, Terminal architecture and app documentation, API component inventory, and development workflow.

This is a focused correction pass, not a certification of all 189 text files. Remaining review areas include the complete architecture and security specifications, keyboard/input policies, media and display documents, third-party compatibility, dependency/license registers, per-component READMEs, Human Interfaces asset provenance, diagnostics, and the remaining Italian/English parity. Each area must be checked against its actual source/configuration before status is changed.


### Additional review checkpoint — 10 December 2026

Reviewed the current feature-branch documentation against the repository tree and the corresponding source/API declarations. The branch contained 187 Markdown files at this checkpoint; the 189 figure above refers to the broader Markdown/reStructuredText/text inventory and is not the Markdown-only count.

Corrections committed during this checkpoint:
- Replaced the obsolete project-identity claim that AureaOS had no bootable/visible desktop with the bounded 7–8 December Lenovo observation and its evidence limits.
- Marked the corresponding no-image/no-desktop statements inside the initial architecture snapshot as historical rather than current.
- Aligned the text/accessibility and application-API architecture with the actual status of `aurea-desktop-api`: evolving internal contracts and initial application-facing foundations, not a released stable SDK or production IPC service.
- Updated the application catalog for the Lenovo desktop milestone, current Aurea Terminal backend work, and the distinction between intended and integrated Aurea Intelligence behavior.
- Expanded the Desktop API README inventory to include Clipboard, accessibility, emoji, text services, notes, calendar and the other exported modules present in `src/lib.rs`.
- Corrected a malformed literal newline in the application developer guide and removed duplicate entries from the test-coverage matrix.
- Compared the Italian and English Aurea Terminal guides for the Clipboard bridge, preference model, semantic command catalog and shortcut map; the corresponding workflow/status statements are aligned.

The reviewed changes were documentation-only. No Rust build, tests, KIWI build, ISO validation or physical-hardware test was run as part of this checkpoint. The feature-branch head at the end of these corrections was `0e12930be4330f4e7055b9a03971acbc99f829ae`; GitHub reported no check runs for that commit. These corrections do not certify the remaining Markdown files.

The systematic review is still open for the full architecture/security set, keyboard/input policies, media/display specifications, third-party compatibility, dependency/license records, remaining component READMEs, Human Interfaces asset provenance, diagnostics and the remaining language parity. Continue from the exact branch head and record each reviewed document family; do not mark the repository-wide documentation pass complete until the full checklist has been exercised.


### Follow-up review checkpoint — 10 December 2026

The next review segment checked the security and dependency registers, license notices, Human Interfaces status and asset documentation, keyboard/input policies, display intelligence, media-format policy, and media-service boundaries against the current source tree.

Additional corrections:
- Marked Num Lock as implemented in compositor source, including enabled-by-default behavior, restoration after XKB layout changes and per-user persistence. The focused persistence tests are present but were not executed in this review.
- Aligned the keyboard shortcut policy with the actual compositor resolver for standalone Super, Super+Tab and the Emoji Picker; the Windows-compatibility table no longer describes the source-level Emoji Picker path as wholly unimplemented.
- Clarified that Noto Sans is a bundled sans-serif candidate, not an approved final system default, consistent with the Human Interfaces font decision.
- Qualified physical visual validation of Trash/context-menu artwork: the desktop/context menu were observed on Lenovo, but individual asset acceptance and full interaction/scale/theme validation remain open.
- Fixed a literal escaped newline in the Display Intelligence document and corrected a duplicated platform name in the English media-format registry.

The reviewed documentation was checked against current source declarations where relevant. No build, test, CI, KIWI, ISO or hardware validation was run. The feature branch remains separate from `main`; no changes were made to `main`. At the start of this follow-up checkpoint, the feature-branch head was `d4a5ad9060b6c9fe339aa578fe8fcb72c05df877`, and GitHub reported no check runs for that commit.

This is still not repository-wide certification. The remaining review must continue through the full Markdown inventory and verify each document against source/configuration, especially older architecture snapshots, component-specific documentation, and every remaining bilingual pair.


### Architecture, Human Interfaces and asset follow-up — 10 December 2026

The next review segment covered the remaining architecture families, the Human Interfaces design specifications and resource inventories, product requirements for emoji/stickers and input compatibility, development workflow notes, and the Italian architecture/product documentation.

Corrections committed during this segment:
- Distinguished the exploratory Appearance/Lumen and Aurea Intelligence target architectures from the current implementation; removed stale wording that described the entire project as embryonic or implied an AI host/runtime already exists.
- Updated the screen-capture documentation from “not implemented” to the actual partial source state: bounded capture/session contracts, worker and inbox, broker-backed authorization, GLES2/EGL offscreen target pool, synchronous RGBA8 readback and an initial authorization-checked screenshot adapter. The active output loop, capture-session delivery, portal/UI, PNG export, recording and PipeWire audio remain incomplete.
- Resolved contradictory milestone statements in the compositor GLES capture design and Text Input Lifecycle record.
- Updated the root README and Technology Principles to describe the compositor and capture implementation at their actual maturity.
- Historical workflow correction recorded on 10 December: Terminal work was then isolated on `feature/aurea-terminal-development`. This exception was explicitly superseded on 11 December by the user's single-branch instruction; all current work is now performed directly on `main`.
- Corrected the Noto Color Emoji asset plan: the font and license are now tracked in the repository and consumed from the source snapshot by the Fedora image hook. The upstream revision/checksum still needs to be recorded; the font is not a substitute for static/animated artwork or the compositor's missing full-color glyph rendering path.
- Corrected the locale flag inventory (13 tracked source flags, 12 active locale entries, with `br.svg` currently unmapped), the cursor validation wording, and a duplicated field phrase in the emoji catalog generator README.
- Aligned Italian documentation with the English/source state for partial screen capture, Clipboard provider behavior and AVIF image-validation limits. The Italian interoperability guide now includes the shared Clipboard contract and its still-missing Shell consent UI.
- Updated the Italian dependency register to distinguish the observed Lenovo desktop session from AVIF decoding evidence on an identified final ISO.

The Human Interfaces design specifications remain specifications, not proof of complete native controls. The wallpaper, icon, cursor, font, sound, and color-profile collections were reviewed as source assets and their runtime boundaries were retained. No unverified visual acceptance, license clearance, or hardware capability was inferred from asset presence.

At this checkpoint the feature branch head is `07d269fd87dd3f35b79591be0d16365a57767fd0`. The branch contains 187 Markdown files and 190 Markdown/reStructuredText/plain-text files in the current inventory. `main` remains at `cbfe2c4e0e629e3a0c623b08146ae8cb58a0e584`; no changes were made to it. GitHub reports zero check runs for the current feature-branch head. This pass was documentation/source inspection only: no Cargo build/tests, CI run, KIWI build, ISO validation, QEMU boot or physical test was run.

The repository-wide review is still open. Remaining work includes systematic relative-link and SPDX/provenance validation across all 187 Markdown files, verification of all remaining source-to-document claims and any bilingual counterparts, and a final cross-document consistency pass after the next implementation block. Do not mark the documentation audit complete until these checks have been performed.


### Relative-link spot check — 10 December 2026

A repository-tree-based relative-link check was run over 40 of the documents modified during this review, including the root README/technology/partnership files, the edited architecture and product specifications, the Italian companions, Human Interfaces asset guides, and the maintenance record. No broken relative file targets were found in that reviewed subset. This is not a full-repository link audit and does not validate external URLs or heading-anchor correctness. The remaining Markdown files still require the same check before the audit can be closed.


### Main-only repository alignment — 11 December 2026

The project owner has explicitly established `main` as the sole working branch. Current policy, contributor guidance, ISO build procedures, product status summaries and the human–AI workflow must all describe direct work on `main`; no internal feature, temporary, development, release or hotfix branches are permitted. Older dated records that mention `feature/aurea-terminal-development` or other branch workflows remain only as historical evidence and must be clearly labelled superseded. They must never be copied into current status, instructions or build procedures.

The repository layout was also consolidated: Human Interfaces design specifications, visual source assets and generated resources now live under `Aurea-Design/`; native Rust primitives remain under `components/aurea-human-interfaces/`. The two locations have distinct responsibilities and must not be rejoined or duplicated.
