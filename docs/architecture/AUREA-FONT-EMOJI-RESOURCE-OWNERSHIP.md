<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Font and Emoji Resource Ownership

## Status

Architecture contract for the font and emoji block. This document defines
resource provenance and the release gates; it does not claim that every gate
is already implemented.

## Non-negotiable ownership rules

1. AureaOS-shipped fonts, emoji artwork, emoji metadata and generated catalogs
   are owned and versioned by the AureaOS repository.
2. The Fedora package repositories are not a source, mirror, fallback or
   acquisition channel for any AureaOS font or emoji resource. This remains
   true even when a Fedora package contains byte-identical upstream data.
3. Fedora may provide platform mechanisms required to consume resources,
   including Fontconfig, FreeType, system libraries and hardware drivers. It
   must not provide the font or emoji payloads consumed as AureaOS resources.
4. A resource's upstream origin and license must be recorded, but its runtime
   bytes and selected version must be retained and pinned in the AureaOS
   repository before distribution.
5. The running system must not download font or emoji payloads from Fedora,
   other distro repositories, or upstream sources. Updates to bundled
   resources arrive only through a reviewed AureaOS release.
6. User-installed fonts are a separate user-data source. They may be indexed
   only when they are genuinely user-provided and are not owned by an RPM
   package. They must never be conflated with the curated AureaOS inventory.
7. RPM-owned fonts are excluded from the AureaOS catalog, even if Fontconfig
   makes them visible. No implicit distro-font fallback may satisfy an
   AureaOS-managed family or emoji role.

## Resource classes and catalog policy

The shared catalog distinguishes these provenance classes:

- **AureaOS curated**: exact repository-pinned files listed by the AureaOS
  manifest. Stable IDs, license metadata, face indexes and selection priority
  come from that manifest.
- **User installed**: fonts installed by the user in approved per-user font
  locations. They are discovered through a dedicated user-font source and
  remain distinguishable from curated resources.
- **Distro/RPM owned**: files owned by any RPM package. They are not imported
  into the AureaOS catalog, irrespective of path, family name, version or
  content hash.

The catalog authority remains the shared AureaOS font service. Platform
discovery is an adapter, not an authority: Fontconfig may help enumerate
candidate metadata, but it cannot decide resource ownership. The platform
adapter must establish provenance before a candidate can enter the catalog.
If ownership cannot be established safely, the candidate is rejected rather
than assumed to be user-installed.

The curated manifest is authoritative for the system default and shipped
semantic roles. User-installed fonts can be selected explicitly by the user.
An application-local font override remains local to that application and must
not mutate the system-wide preference.

## ISO package-resolution gate

Removing RPM packages in `config.sh` after KIWI has installed them is not
prevention and does not meet the no-download requirement.

The Fedora KIWI profile carries a mandatory `post_bootstrap.sh` hook in
the same image-description directory. KIWI executes this conventional hook
after bootstrap and before installing the image package set. The ISO build
preflight refuses a profile missing the hook.

The bootstrap package set is deliberately minimal: GRUB packages are installed
only in the image transaction, after the exclusion policy is active. The
bootstrap explicitly includes `coreutils`, `gawk` and the RPM query tool
required by the hook. Because bootstrap has already downloaded its own
dependencies before the hook runs, the hook first audits the installed RPM
database and fails closed if any Fedora font-payload package was pulled in
during bootstrap. It then configures the bootstrapped root's DNF5 global
`excludepkgs` filter for Fedora font-payload package patterns
(`google-noto-*`, `*-fonts`, `*-font` and `*-font-*`). Finally, it queries
the available package set and fails closed if matching font packages remain
visible. This makes the bootstrap boundary explicit rather than claiming that
a post-bootstrap hook can retroactively prevent bootstrap downloads.

The final `config.sh` no longer removes Noto packages as a cleanup operation.
It rejects an image if matching Fedora font payload RPMs are installed. This
is a defense-in-depth audit, not the primary prevention mechanism. Fedora's
Fontconfig/FreeType infrastructure remains available; those packages are not
font payloads.

The configuration change is now present in the repository. Its behavior in
the actual Fedora 45 KIWI/DNF5 transaction, including proof that no matching
font RPM is downloaded, remains an explicit release-validation gate. No ISO
build or validation has been run during this implementation block.

## Emoji data and artwork

The repository now retains a pinned Unicode Emoji 18.0 / CLDR 49.1 input set
under `assets/emoji/data/`: the qualification test, RGI sequence and ZWJ
sequence data, emoji variation sequences, emoji properties, and English and
Italian CLDR annotations. The immutable upstream commits, byte lengths,
SHA-256 digests and Unicode License V3 notice are recorded in
`assets/emoji/metadata/source-manifest.toml` and
`assets/emoji/licenses/UNICODE-LICENSE.txt`.

The selected Unicode source repository commit is
`243a758f24ad7d9a900235c580d3ac97de8668e8`; the selected CLDR 49.1 source
commit is `1b98531561a28455c66522b7fdff24718433472a`. The inputs are retained
in AureaOS itself; neither the runtime nor the generator fetches them from
Fedora or from the network.

The deterministic generator consumes `emoji-test.txt` for the fully-qualified
repertoire, order, groups and fallback names; `emoji-data.txt` for the official
`Emoji_Presentation` scalar ranges; and CLDR annotation XML for localized
names and search terms. Before generation it validates every retained source
file against the manifest's byte length and SHA-256 digest, checks the pinned
versions/locales, and rejects unpinned or out-of-repository inputs. CLDR lookup
normalizes U+FE0F because the official annotation keys omit that selector,
while preserving the fully-qualified Unicode glyph in the catalog. The other
pinned Unicode sequence/property files remain available for complete sequence
auditing and subsequent renderer/API integration.

The committed generated catalog now contains all 3,963 fully-qualified
Unicode Emoji 18.0 entries, including flags, keycaps, skin-tone variants and
ZWJ sequences, plus 1,715 explicit skin-tone variant relationships and 80
merged `Emoji_Presentation` ranges. Unicode fallback names keep entries
searchable when CLDR does not provide an individual annotation. The desktop
API exposes the pinned presentation classifier; Terminal passes that intent
into shared font fallback so the AureaOS-owned color emoji face is preferred
for emoji presentation and text faces remain preferred for text presentation.
`catalog-source.toml` records the exact source hashes, versions, locales and
generated counts. The catalog is generated data, not a hand-maintained sample.

Emoji artwork/font payloads are separately pinned AureaOS assets. The
curated font manifest now identifies the AureaOS-owned color emoji face, and
fallback ranking honors emoji-versus-text presentation without consulting
Fedora's font inventory. The renderer must explicitly select the AureaOS-owned
emoji face; a distro font must not silently replace it when a glyph is missing.
UI Paint now has a modular `TextRunManager`: it resolves complete
grapheme clusters through the shared catalog, uses HarfRust-shaped output to
check coverage, applies the pinned Unicode presentation classifier, and
groups adjacent clusters by selected face before shaping each run. Its color
bitmap rasterizer remains a separate rendering stage. Panel Preview now consumes this shared run manager through UI Paint, with an
explicit pixel-format adapter for its premultiplied RGBA8 surface. Aurea
Terminal's proportional window-chrome text also uses UI Paint and the shared
run manager; its monospace grid renderer remains a specialized cell-layout
adapter and still needs alignment with the shared variation and resource
contracts. The compositor, Shell and remaining application drawing paths still
need migration; these integrations do not establish end-to-end color emoji
rendering across AureaOS. Missing coverage is
handled by the explicit primary-face missing-glyph policy, not by distro
fallback.

## Implementation and release gates

The font/emoji block is not complete until all of the following are true:

1. ISO package resolution excludes Fedora font payloads before download, with
   transaction evidence and a final RPM/file ownership audit.
2. The Fontconfig adapter rejects RPM-owned files and admits only approved
   user-installed fonts from explicit user roots; unknown ownership fails
   closed and global Fontconfig paths cannot enter as user fonts.
3. Curated files are loaded only from the AureaOS manifest and their exact
   repository-pinned bytes are verified.
4. The system default, semantic roles, application overrides and user fonts
   resolve through the single shared catalog authority.
5. The cross-process FontCatalog1 transport and client expose face metadata
   and immutable face bytes without leaking filesystem paths.
6. Shell, compositor, UI Paint, Terminal and every application drawing path
   consume the shared catalog rather than privately constructing independent
   font inventories. Panel Preview is already migrated to UI Paint.
7. Variable-font coordinates are consistently applied to shaping, metrics,
   rasterization and cache identity.
8. The full Unicode/CLDR input set is retained, licensed and pinned; the
   complete 3,963-entry catalog and 1,715 skin-tone relationships are generated
   from those sources and committed with their provenance manifest.
9. Color emoji rendering explicitly uses the AureaOS-owned color font and
   correctly handles variation selectors, modifiers, flags and ZWJ clusters.
10. Documentation, asset register and provenance records agree with the
    shipped files and actual runtime behavior.

No build, test, formatting, ISO generation or validation campaign is part of
this implementation sequence. Those activities remain deferred until the
whole block is complete and explicitly authorized.
