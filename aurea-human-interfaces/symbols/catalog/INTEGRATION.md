<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Symbol Integration

## Purpose

Describe the future integration direction for symbols in AureaOS applications. The semantic Rust API and verified source mappings are implemented in `components/aurea-human-interfaces/src/symbols.rs`. This document also describes the remaining runtime integration work.

## Intended request model

Applications should request verified AureaOS semantic names rather than upstream Fluent filenames or source paths. Names such as `folder`, `document-open`, `settings`, `network-wireless` and `window-close` are examples only until their mappings are verified.

## Mapping requirements

Each verified mapping records:
- stable AureaOS semantic name;
- exact upstream asset filename and source path, if third-party;
- verified variant;
- source dimensions/metadata where relevant;
- license/provenance reference.

Never infer a mapping from a similar-looking filename. If no retained source is suitable, create original AureaOS artwork or explicitly defer the symbol.

## Variants and sizing

Regular/Filled variants and source sizes must be verified per asset. The future API should define stable logical sizes and a predictable fallback when a variant is unavailable. Do not claim every source asset provides every variant or size.

## Runtime direction

The shared interface hides upstream paths from callers. `SymbolName` provides stable semantic names, `SymbolVariant` selects Regular/Filled, and `SymbolSource` returns the exact retained SVG path. The current API is a source catalog only: asset packaging, logical sizing, fallback behavior and runtime loading remain to be implemented alongside the shared AureaOS UI library.

The source collection remains curated. Expansion is driven by actual shell and application requirements, not a goal to mirror the entire upstream pack.
