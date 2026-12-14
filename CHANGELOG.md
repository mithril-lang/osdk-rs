# Changelog

<!-- ontology-document: doc-changelog -->

## 0.2.0 - 2026-12-02

- Added `--from-maker-ir` for ontology JSON produced by `@osdk/maker`.
- Added `--from-mithril-ir` for one Mithril canonical IR file or a directory of
  `*.ir.json` files.
- Added `--from-mts` convenience generation through the pinned
  `@osdk/maker@0.94.0` command.
- Added object properties, primary keys, actions, links, interfaces, shared
  properties, and value-type normalization.
- Added typed link loaders when both endpoints are present in generated output.
- Added warnings and `// unsupported: ...` comments for constructs that cannot
  be represented, while continuing deterministic generation.
- Added verbatim Mithril fixtures, golden tests, and generated-code compilation
  coverage against `osdk-rs`.
- Preserved the existing Foundry `--metadata` and live `--url` inputs.

## 0.1.0 - 2026-12-01

- Initial `osdk-rs` runtime and Foundry metadata code generator release.
