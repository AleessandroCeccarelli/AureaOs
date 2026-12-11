<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Product documentation index

This directory defines AureaOS product behavior, user experience, application scope and compatibility targets. It separates product intent from implementation status and identifies one canonical document for each subject.

## Authority and reading order

| Subject | Canonical document | Authority and boundary |
|---|---|---|
| First-party applications, system tools, services, names, release scope and status | [Application and Component Catalog](APPLICATION-CATALOG.md) | **Authoritative product inventory.** Use this for current names, status labels, language/technology choices and Roma 1.0 scope. It is not proof of implementation; verify implementation in source and architecture documentation. |
| Desktop visual language and intended user experience | [AureaOS UI Specification](AUREAOS-UI-SPEC.md) | **Authoritative cross-desktop UX direction.** Defines intended appearance and behavior for Shell, Dock, Launcher, Quick Settings, notifications, capture, accessibility and motion. It is not an implementation checklist or status report. |
| Desktop and application shortcut conventions and runtime status | [Keyboard Shortcut Policy](KEYBOARD-SHORTCUT-POLICY.md) | **Canonical shortcut policy and status catalogue.** Owns preferred AureaOS bindings and distinguishes application shortcuts from global desktop shortcuts. |
| Windows 11 shortcut comparison | [Windows 11 Keyboard Shortcut Compatibility](WINDOWS-11-KEYBOARD-SHORTCUT-COMPATIBILITY.md) | Compatibility cross-reference for Windows users. It supplements, but does not replace, the canonical Keyboard Shortcut Policy. If the documents differ, the policy owns AureaOS intent and runtime status. |
| Keyboard hardware, special keys and Num Lock | [Keyboard Hardware and Special Input Policy](KEYBOARD-HARDWARE-INPUT-POLICY.md) | Canonical product policy for hardware event classes, semantic destinations and special-key behavior. Its explicit implementation notes are bounded to the features named there. |
| Keyboard layouts, input-language boundaries and peripheral extension architecture | [Keyboard, Pointer and Vendor Extension Policy](KEYBOARD-LAYOUT-AND-VENDOR-EXTENSION-POLICY.md) | Canonical intended architecture for XKB layout management, pointer baseline and optional vendor extensions. Does not claim dynamic layout management or vendor extensions are implemented. |
| Third-party keyboard, mouse and productivity peripherals | [Third-Party Input Device Compatibility](THIRD-PARTY-INPUT-COMPATIBILITY.md) | Research-backed compatibility model and implementation guidance. It is not a device certification list or a promise of proprietary vendor compatibility. |
| Emoji and sticker assets, Unicode data and licensing | [Emoji & Sticker Asset Plan](EMOJI-STICKER-ASSET-PLAN.md) | Canonical acquisition, provenance, licensing and integration checklist. Asset acquisition is distinct from a complete interactive Emoji Picker. |
| Visio, Sonus and Explora product concepts | [First-Party Application Concepts](PLANNED-APPLICATIONS.md) | Detailed requirements and concepts for these named applications only. It is intentionally narrower than the full application inventory; the Application Catalog owns overall status and release scope. |
| Printer, scanner and Resource Monitor requirements | [Planned System Tools](PLANNED-SYSTEM-TOOLS.md) | Detailed user-facing requirements for these tools. They remain planned unless the Application Catalog and implementation evidence say otherwise. |

## Product status rules

1. **Product intent is not implementation.** A design, requirement, compatibility target, planned application or roadmap entry does not prove that code exists or works.
2. **The Application and Component Catalog owns the product inventory.** Do not create competing application lists or independently redefine release scope in concept documents.
3. **Source code owns source-level implementation facts.** For implementation status, inspect the current `main` tree. Architecture documents explain technical boundaries; product documents explain desired user outcomes.
4. **Verification is revision-specific.** Build, CI, automated test and physical-hardware claims must identify the exact commit or image they validate. Historical results must remain labelled historical.
5. **Use explicit status vocabulary.** Keep `Implemented`, `Implemented prototype`, `Implemented foundation`, `Planned`, `Candidate` and `Undecided` distinct. Do not promote a resolver, API contract, static visual or unit test into a claim of end-to-end feature completion.
6. **Keep one owner per subject.** Other documents may link to or summarize the canonical source, but must not silently become a competing authority.
7. **Update the index when product documents are added, moved, renamed or reassigned.**

## Deliberate overlaps and boundaries

- The Keyboard Shortcut Policy owns AureaOS shortcut intent and status. The Windows 11 compatibility document records the comparison view. Hardware policy owns how special physical keys map to semantic services; the layout/vendor policy owns layout and optional extension architecture. Third-party compatibility provides supporting research and a layered interoperability model.
- The UI Specification describes the intended user experience. The Application Catalog reports product-level status. Architecture documentation and source code determine which pieces exist and how they are implemented.
- Planned Applications is a focused concept document, not a second application catalogue. Planned System Tools provides detailed requirements for three planned tools; it does not override their status in the catalog.
- The Emoji Asset Plan governs source assets, Unicode data and licensing. It does not by itself deliver the picker, full color-glyph rendering, search, recents, insertion or animated-media presentation.

## Maintenance

Keep this index concise and update it in the same commit as any structural change to `docs/product/`. Prefer correcting a canonical source over adding a second document that repeats it.
