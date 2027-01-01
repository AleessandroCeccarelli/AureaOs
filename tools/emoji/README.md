# Emoji catalog generation

The generated Rust catalog is derived from the exact Unicode Emoji 18.0
`emoji-test.txt` file and one or more matching CLDR common annotations XML
files. The script intentionally performs no network access. The exact
source revisions, licenses and SHA-256 digests are retained in the repository
source manifest; updates require a reviewed manifest change.

## Pinned inputs

AureaOS retains the exact source data used by the catalog under
`assets/emoji/data/`:

- Unicode Emoji 18.0: `assets/emoji/data/unicode-18.0/`
- Unicode CLDR 49.1 annotations: `assets/emoji/data/cldr-49.1/annotations/`
- English and Italian are the currently imported search locales.
- The complete source, repository commits, byte lengths and SHA-256 digests
  are recorded in `assets/emoji/metadata/source-manifest.toml`.
- The Unicode License V3 notice is retained at
  `assets/emoji/licenses/UNICODE-LICENSE.txt`.

Unicode source repository commit:
`243a758f24ad7d9a900235c580d3ac97de8668e8`.

CLDR release tag and source commit:
`release-49-1` /
`1b98531561a28455c66522b7fdff24718433472a`.

The selected CLDR 49.1 release includes annotations updated for Unicode 18.
Do not replace these files with distro packages, unpinned downloads, or a
different CLDR release without updating the source manifest and reviewing
version alignment and licensing. Source files retain their upstream headers;
the Unicode License V3 notice accompanies the complete data set.

Before generation, the script verifies every retained source file against the
manifest's exact byte length and SHA-256 digest, checks the pinned Unicode/CLDR
versions and locale list, and rejects inputs outside the repository or absent
from the manifest. CLDR annotation keys omit U+FE0F; lookup normalizes that
selector while preserving the original fully-qualified sequence in the catalog.

## Generate

From the repository root, use only the retained inputs:

```bash
python3 tools/emoji/generate_catalog.py \
  --emoji-test assets/emoji/data/unicode-18.0/emoji-test.txt \
  --emoji-data assets/emoji/data/unicode-18.0/emoji-data.txt \
  --cldr-annotations en=assets/emoji/data/cldr-49.1/annotations/en.xml \
  --cldr-annotations it=assets/emoji/data/cldr-49.1/annotations/it.xml
```

The generator performs no network access. It consumes `emoji-test.txt` for
the fully-qualified repertoire, official order, groups and Unicode fallback
names, `emoji-data.txt` for the default Emoji_Presentation scalar ranges, and
the selected CLDR annotation XML files for localized short names and search
terms. CLDR's omission of U+FE0F from annotation keys is handled
without modifying the original emoji graphemes. The matching
`emoji-sequences.txt`, `emoji-zwj-sequences.txt`,
`emoji-variation-sequences.txt` remain pinned for complete sequence/property
auditing and subsequent renderer/API integration.

The generator writes:

- `Aurea-APIs/aurea-desktop-api/src/emoji_catalog_generated.rs`
- `assets/emoji/metadata/catalog-source.toml`

The generated manifest records the Unicode repertoire and emoji-property
SHA-256 digests, each locale's CLDR input SHA-256, locale list, Unicode and
CLDR versions, fully-qualified entry count, skin-tone variant count and
merged emoji-presentation range count. The source
manifest separately pins every retained input and its upstream provenance.
The current committed catalog contains 3,963 fully-qualified entries,
1,715 skin-tone variant relationships and 80 merged Emoji_Presentation ranges. Unicode fallback names ensure every
entry has at least one search term even when CLDR has no annotation for that
sequence.

## Catalog policy

- Only `fully-qualified` entries from `emoji-test.txt` are emitted.
- Official Unicode group order and sequence order are preserved.
- Skin tones, flags, keycaps, family groups, professions and ZWJ sequences remain complete grapheme strings.
- Family, couple and profession sequences remain ordinary selectable catalog entries; they are not split into artificial component emoji.
- Fully-qualified skin-tone sequences are linked to an unmodified base only when that base is present in the same Unicode input; the generated `EMOJI_VARIANTS` table keeps them out of top-level categories and exposes them as variants of that base.
- Short names and keywords from every supplied CLDR locale feed the shared
  search index.
- Components and unqualified duplicates are not emitted as standalone choices.
- The generated Rust catalog and `catalog-source.toml` are committed outputs;
  regenerate both from the retained, verified inputs whenever the pinned data
  or generator changes.
