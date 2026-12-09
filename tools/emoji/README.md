# Emoji catalog generation

The generated Rust catalog is derived from the exact Unicode Emoji 18.0
`emoji-test.txt` file and one or more matching CLDR common annotations XML
files. The script intentionally performs no network access: source acquisition,
version review, license review and checksum recording remain explicit steps.

## Inputs

- Unicode: https://www.unicode.org/Public/emoji/18.0/emoji-test.txt
- CLDR: matching release locale files under `common/annotations/` from
  https://github.com/unicode-org/cldr

Use the same CLDR release selected for the Unicode 18.0 data. Do not mix
unreviewed releases or substitute unofficial mirrors.

## Generate

From the repository root, provide one argument per searchable language:

```bash
python3 tools/emoji/generate_catalog.py \
  --emoji-test /path/to/emoji-test.txt \
  --cldr-annotations en=/path/to/cldr/common/annotations/en.xml \
  --cldr-annotations it=/path/to/cldr/common/annotations/it.xml
```

Add further supported CLDR locales by repeating `--cldr-annotations`.
English is used as the preferred primary annotation when supplied; all
provided locales contribute their short names and keywords to the shared
search index. Thus users can search in any imported language without changing
the active desktop language. The generated index intentionally does not claim
to provide locale-specific display names yet.

The generator writes:

- `components/aurea-desktop-api/src/emoji_catalog_generated.rs`
- `assets/emoji/metadata/catalog-source.toml`

The manifest records the Unicode input SHA-256, each locale's CLDR input
SHA-256, locale list, Unicode version and generated fully-qualified entry
count and skin-tone variant count and skin-tone variant count. Keep downloaded source files and their upstream release/commit
provenance with the asset-import records; the generated manifest is not a
substitute for source licenses.

## Catalog policy

- Only `fully-qualified` entries from `emoji-test.txt` are emitted.
- Official Unicode group order and sequence order are preserved.
- Skin tones, flags, keycaps, family groups, professions and ZWJ sequences remain complete grapheme strings.
- Family, couple and profession sequences remain ordinary selectable catalog entries; they are not split into artificial component emoji.
- Fully-qualified skin-tone sequences are linked to an unmodified base only when that base is present in the same Unicode input; the generated `EMOJI_VARIANTS` table keeps them out of top-level categories and exposes them as variants of that base.
- Short names and keywords from every supplied CLDR locale feed the shared
  search index.
- Components and unqualified duplicates are not emitted as standalone choices.
- The curated Rust sample remains authoritative until the official inputs have
  been acquired, reviewed and generated. Do not claim full catalog coverage
  before that replacement is committed.
