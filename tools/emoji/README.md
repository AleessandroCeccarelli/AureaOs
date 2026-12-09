# Emoji catalog generation

The generated Rust catalog is derived from the exact Unicode Emoji 18.0
`emoji-test.txt` file and a matching CLDR common annotations XML file.
The script intentionally performs no network access: source acquisition,
version review, license review and checksum recording remain explicit steps.

## Inputs

- Unicode: https://www.unicode.org/Public/emoji/18.0/emoji-test.txt
- CLDR: the matching release's `common/annotations/en.xml` from
  https://github.com/unicode-org/cldr

Use the same CLDR release selected for the Unicode 18.0 data. Do not mix
unreviewed releases or substitute unofficial mirrors.

## Generate

From the repository root:

```bash
python3 tools/emoji/generate_catalog.py \
  --emoji-test /path/to/emoji-test.txt \
  --cldr-annotations /path/to/cldr/common/annotations/en.xml \
  --locale en
```

The generator writes:

- `components/aurea-desktop-api/src/emoji_catalog_generated.rs`
- `assets/emoji/metadata/catalog-source.toml`

The manifest records both input SHA-256 digests, the Unicode version, CLDR
locale and generated fully-qualified entry count. Keep the downloaded source
files and their upstream release/commit provenance with the asset-import
records; the generated manifest is not a substitute for source licenses.

## Catalog policy

- Only `fully-qualified` entries from `emoji-test.txt` are emitted.
- Official Unicode group order and sequence order are preserved.
- Skin tones, flags, keycaps and ZWJ sequences remain complete grapheme strings.
- CLDR short names and keywords feed the shared search index.
- Components and unqualified duplicates are not emitted as standalone choices.
- The curated Rust sample remains authoritative until the official inputs have
  been acquired, reviewed and generated. Do not claim full catalog coverage
  before that replacement is committed.
