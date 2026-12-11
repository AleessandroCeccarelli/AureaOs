<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Symbol Naming Convention

## Purpose

This document defines stable semantic names for symbols exposed by Human Interfaces. Names are independent of Fluent source filenames and should integrate naturally with Linux desktop conventions.

The catalog is a semantic interface, not a renaming of Microsoft's source assets. Keep upstream files and their provenance intact.

## Naming rules

Symbol identifiers must:

- use lowercase ASCII words separated by hyphens;
- describe the function or meaning, not the artwork's visual appearance;
- use established Linux/Freedesktop icon names when a suitable standard name exists;
- remain stable even if the underlying Fluent asset changes;
- avoid vendor names, upstream filenames, file extensions, sizes and style variants;
- avoid inventing aliases that duplicate an existing semantic name.

Use the Freedesktop Icon Naming Specification and common GTK/Linux desktop terminology as the compatibility reference for icon-theme-facing names. Do not assume Linux has one universal naming registry: a name is a compatibility choice, not a guarantee that every desktop environment provides that icon.

## Preferred naming order

1. **Established desktop name:** use a recognized Freedesktop/Linux icon name where its meaning matches, such as `network-wireless`, `network-wired`, `bluetooth`, `printer`, `audio-volume-high`, `folder`, `document-open`, `edit-copy`, or `system-shutdown`.
2. **AureaOS semantic name:** where no suitable established name exists, use a clear lowercase hyphenated name. Prefix it with `aurea-` only when needed to avoid collisions or to identify a genuinely AureaOS-specific concept.
3. **Explicitly deferred:** if the retained Fluent subset has no suitable artwork, do not point to a vaguely similar symbol. Record the missing asset and obtain the exact additional Fluent symbol or defer it.

Examples above define naming style and compatibility intent; they do not assert that every name is already present in the verified catalog.

## Source mapping

For every approved symbol, record:

- the stable semantic name exposed by AureaOS;
- the exact retained Fluent source path and filename;
- the verified variant (`regular` or `filled`) and source size;
- the upstream project and MIT license/provenance;
- whether the mapping is confirmed or still pending visual review.

Never infer a mapping from a similar filename. Keep Microsoft's original filenames unchanged. The mapping layer translates the Linux-friendly semantic name to the exact Fluent asset.

## Variants

Variants are metadata, not part of the semantic name. For example, callers request `network-wireless`; Human Interfaces chooses a verified regular or filled asset according to the component's state and design rules.

Do not assume both variants exist for a future asset. Verify each file independently and define a predictable fallback in the shared loader.

## Runtime boundary

Desktop components and applications must request symbols through Human Interfaces. They must not embed Fluent paths, duplicate SVGs, or depend on upstream directory names. The shared catalog owns lookup, variant selection, packaging and fallback behavior.

## Consistency

Before adding a name, check the existing catalog and Linux desktop terminology. Prefer one canonical name per meaning. Keep action/object names where they are clearer than a generic object name, for example `document-open` and `window-close`.
