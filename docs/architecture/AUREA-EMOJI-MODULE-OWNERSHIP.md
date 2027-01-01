<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Emoji Module Ownership

## Purpose

The desktop API owns the renderer-independent Unicode emoji catalog and the
shared picker/search/presentation contracts. Emoji metadata is not discovered
from Fedora, Fontconfig or the host desktop. Runtime data comes from the
generated catalog committed with AureaOS and pinned Unicode/CLDR provenance.

## Module layout

```text
Aurea-APIs/aurea-desktop-api/src/
├── emoji.rs
├── emoji/
│   ├── manager.rs
│   ├── catalog.rs
│   ├── categories.rs
│   ├── search.rs
│   ├── picker.rs
│   └── presentation.rs
└── emoji_catalog_generated.rs
```

## Single responsibility

| Module | Responsibility |
| --- | --- |
| `emoji.rs` | Stable public module boundary and exports. |
| `emoji/manager.rs` | Coordinates catalog selection, search, variants, picker and presentation operations. |
| `emoji/catalog.rs` | Defines catalog entry/selection/variant types and includes generated Unicode data. |
| `emoji/categories.rs` | Owns stable category IDs and localized display labels. |
| `emoji/search.rs` | Owns normalization, aliases, cached search index and relevance ranking. |
| `emoji/picker.rs` | Owns recent-first and category-filtered picker ordering. |
| `emoji/presentation.rs` | Applies Unicode Emoji_Presentation and VS15/VS16 rules. |
| `emoji_catalog_generated.rs` | Generated Unicode/CLDR catalog, skin-tone relationships and presentation ranges. |

The manager is the coordination surface. Search, category labels, picker
ordering, generated data and Unicode presentation remain separate components.
The generated file is never edited manually.

## Runtime contract

- Catalog entries preserve complete Unicode grapheme sequences.
- Variants remain attached to their base emoji and do not become categories.
- Search uses the retained multilingual CLDR annotations and Unicode fallback
  names; it does not fetch metadata at runtime.
- VS15 and VS16 are preserved and influence text-versus-emoji presentation.
- UI Paint consumes the same presentation classifier and the shared font
  catalog; it does not maintain a second emoji property table.
- Unsupported or missing font coverage follows an explicit AureaOS fallback
  policy. It must never silently resolve to a Fedora font payload.

## Remaining work

1. Verify complete grapheme coverage and color bitmap behavior against the
   full Unicode 18.0 sequence set.
2. Connect the manager to all picker surfaces and the cross-process desktop
   API transport.
3. Add recent/favorites persistence and localized category resources through
   explicit AureaOS-owned services, not host desktop settings.
4. Keep visual assets, fonts, sequence metadata and licenses pinned and
   versioned together.

No build or test campaign is run during this implementation sequence. The
complete Fonts & Emoji block remains open until rendering and every consumer
are connected and validated.
