<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS locale flag artwork

The 13 4:3 SVG source flags in this directory are vendored from
[flag-icons](https://github.com/lipis/flag-icons), distributed under the
MIT license. The upstream license is retained in `source/LICENSE`.

| Locale | Asset | Display name |
|---|---|---|
| it-IT | it | Italiano |
| en-US | us | English (United States) |
| en-GB | gb | English (United Kingdom) |
| de-DE | de | Deutsch |
| fr-FR | fr | Français |
| es-ES | es | Español |
| pt | pt | Português |
| nl-NL | nl | Nederlands |
| pl-PL | pl | Polski |
| ru-RU | ru | Русский |
| ja-JP | jp | 日本語 |
| zh-CN | cn | 简体中文 |

The current locale table contains 12 active entries. `source/br.svg` is retained in the upstream asset set but is not currently mapped to an active locale entry.

Flags are representative locale markers, not language identifiers. The UI must
always show the native language name. US and UK English remain distinct. Portuguese uses a language-level `pt` identifier and a generic display name; the current catalog follows European Portuguese wording. The Portuguese flag is only a visual hint, not a regional locale identifier.

Arabic and other RTL languages are intentionally deferred until AureaOS has
complete right-to-left layout and translation support.

Run `tools/assets/render-locale-flags.sh` to generate 48×36 premultiplied RGBA8
payloads in `generated/`. The Fedora KIWI hook installs those payloads for
offline use at `/usr/share/aureaos/human-interfaces/flags/`.
