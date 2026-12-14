# Mithril Ontology-as-Code fixtures

<!-- ontology-document: doc-osdk-rs-gen-tests-fixtures-mithril-readme -->

These files are copied verbatim from `mithril-lang/mithril-fund` commit
`fd028697bd7fbd66d4f313551bc9184c7a9ff9d1` (2026-12-02).

- `admission-v1.ir.json`, `admission-v1.mts`, `admission-v1.maker.json`
- `deferred-work-v1.ir.json`, `deferred-work-v1.mts`, `deferred-work-v1.maker.json`
- `org-objects-v1.ir.json`, `org-objects-v1.mts`, `org-objects-v1.maker.json`

The `.ir.json` and `.mts` files came from `ontology/osdk/` unchanged. The
`.maker.json` files were generated with the repository's pinned
`@osdk/maker@0.94.0` using:

```sh
node node_modules/@osdk/maker/bin/maker.mjs -i ontology/osdk/<name>.mts -o <name>.maker.json
```

The MTS modules import `@osdk/maker`, so their source location must be able to
resolve that package (for example inside a Node project with the dependency
installed, or with a `node_modules` symlink beside the temporary source).
