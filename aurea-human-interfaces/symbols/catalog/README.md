<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Symbol Catalog

## Purpose

The catalog defines stable semantic names and functional categories for symbols used across the desktop and first-party applications. Human Interfaces is the single authority for symbol lookup and shared controls.

The catalog is being built incrementally. A documented naming rule is not, by itself, a verified asset mapping or an implemented runtime interface.

## Naming convention

Prefer established Linux/Freedesktop desktop icon names when their meaning matches. Use lowercase hyphenated semantic names and keep them independent of Microsoft Fluent filenames. If no established Linux name fits, use a clear AureaOS semantic name and add an `aurea-` prefix only when needed to avoid collisions or identify a genuinely AureaOS-specific concept.

See `NAMING-CONVENTION.md` for the rules and `CATEGORIES.md` for functional groups. The Linux-friendly name is the public interface; it does not rename or modify the upstream Fluent file.

## Source mapping

Where a Fluent reference asset is used, record its exact upstream filename and source location, including verified variant and size. Preserve Microsoft's original filename, MIT license and provenance. The retained source collection is intentionally curated and is not a complete upstream mirror.

A missing source mapping must not be guessed. If the required symbol is absent, obtain the appropriate asset from Microsoft Fluent UI System Icons, preserve its license/provenance, or explicitly defer it.

## Launcher power controls

The Launcher uses the semantic names `system-shutdown`, `system-restart` and `system-suspend`. They map to the retained Microsoft Fluent Power, Arrow Clockwise and Power symbols respectively. The curated Fluent subset has no dedicated computer-suspend glyph, so the Standby control uses the generic Power symbol alongside its explicit label. The Fluent Sleep symbol is not suitable: its artwork represents sleep sounds/music.

## Application usage

Desktop components and applications request semantic symbols through Human Interfaces, never by hard-coding Fluent source paths or copying SVG assets into their own modules. Human Interfaces owns the mapping, variant choice, fallback, packaging and eventual runtime loader.

The Rust semantic source-mapping API exists in `components/aurea-human-interfaces/src/symbols.rs`; a general-purpose runtime symbol loader/service is still incomplete. Do not mistake a catalog mapping or retained SVG source for a packaged runtime asset unless its build and installation path is explicitly connected. Shared buttons and controls likewise remain owned by the Human Interfaces component contracts and implementations.
