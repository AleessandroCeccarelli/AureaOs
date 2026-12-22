<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# External Resources Review

This document tracks third-party resources that may help AureaOS. It is a research register, not an approval to import assets. The directory `external-resources/` is reserved for material awaiting review; it is not an approved runtime asset collection.

## Existing unclassified material

The current repository tree contains `external-resources/87126BA7-D698-4610-9AAC-00510AE16E32.png` (2,155,498 bytes). Its creator, source, license, purpose and modification history are not established by the available repository documentation. The earlier statement that this directory was empty is therefore obsolete. Keep this file out of runtime packaging until its provenance and redistribution rights are established. Do not delete or relabel it based only on its opaque filename. Track the resolution in [the Asset Register](ASSET-REGISTER.md).

## Selection principles

- Prefer permissive, redistribution-friendly licenses such as MIT, ISC or Apache-2.0.
- Read the actual upstream license at the exact revision being considered; do not rely only on a catalog or search result.
- Preserve copyright, license and NOTICE files as required.
- Record the upstream repository, pinned release or commit, individual asset paths, authors where available, modifications and intended use.
- Exclude third-party brand marks unless the relevant trademark owner separately authorizes the use.
- Do not duplicate AureaOS artwork or the curated Fluent UI subset without a demonstrated gap.
- Keep third-party assets separate from original AureaOS assets. The repository's GPL license does not relicense them.

## Candidates worth keeping on the radar

| Resource | Upstream license | Potential value | Current decision |
|---|---|---|---|
| [Tabler Icons](https://github.com/tabler/tabler-icons) | MIT | Broad set of generic interface symbols; useful only to fill semantic gaps not covered by AureaOS artwork or the existing Fluent UI subset. | **Best fallback candidate.** Do not import the full pack; select individual generic SVGs only after visual and license review. Preserve MIT notice. |
| [Lucide](https://github.com/lucide-icons/lucide) | ISC; the upstream LICENSE also includes a separate MIT notice for Feather-derived icons. | Consistent outline symbols and a useful source for missing basic UI concepts. | **Secondary fallback.** Preserve the applicable ISC and MIT notices; verify provenance for each selected asset. |
| [Phosphor Icons](https://github.com/phosphor-icons/core) | MIT | Multiple weights can help when a specific visual hierarchy is needed. | **Optional research source.** Its multiple weights may introduce visual inconsistency; do not mix styles without a deliberate design decision. |
| [Folder11](https://github.com/icon11-community/Folder11) | No formal repository-wide license. Written project-specific permission was granted in [issue #214](https://github.com/icon11-community/Folder11/issues/214): use, modification and redistribution of base folder designs are allowed; third-party logos and trademarks are expressly excluded. The maintainer also warned that some artwork may be derived from untracked external sources. | Selected generic folder designs can replace provisional AureaOS folder artwork where provenance is sufficiently clear. | **Conditional approval for individually reviewed base-folder assets only.** Do not mirror or bulk-import the complete collection. Exclude brand marks and assets with uncertain third-party provenance. Attribution by linking to the upstream repository is sufficient; retain a local record of the permission and exclusions.

## Not selected for now

- Large icon packs that substantially duplicate the existing AureaOS and Fluent UI collections.
- Brand-logo libraries: an open-source file license does not itself grant trademark permission.
- Collections with share-alike or attribution obligations that add complexity without a concrete product need.
- Whole desktop themes or icon themes: AureaOS has its own visual identity and does not adopt external desktop themes.

## Current repository context

AureaOS already maintains:
- Original application, system and Fides folder artwork under `icons/`.
- A curated Microsoft Fluent UI System Icons subset under `symbols/source/fluent-ui/`, with its MIT license retained.
- Fonts, cursors, illustrations, wallpapers and sounds in their existing dedicated collections.

For that reason, the next useful contribution from an external icon source should solve a documented missing concept, not expand the collection for its own sake.

## Import checklist

Before copying any file into `external-resources/`:

1. Identify the exact upstream file, author and immutable release/commit.
2. Inspect the file itself for embedded logos, trademarks, raster images or uncertain provenance.
3. Verify the applicable license or written permission covers copying, modification and redistribution in the intended AureaOS distribution.
4. Add the original license/permission record and attribution.
5. Record any modifications and keep the original source separately where appropriate.
6. Review the result against AureaOS visual and accessibility guidelines.

No third-party asset is approved for packaging merely because it appears in this research register.

_Last reviewed: 2026-11-19._
