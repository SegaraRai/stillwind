---
"@stillwind/cli": minor
"@stillwind/analysis": minor
---

`stillwind check`, `stillwind lint`, and `stillwind fmt --check` now store the result of each file in `node_modules/.cache/stillwind` and reuse it in later runs while the file, the source files that it imports, the configuration, the stylesheets, and the TypeScript inputs stay the same. A repeated check of a 230-file SvelteKit project takes about 2 seconds instead of 9. Pass `--no-cache` to analyze every file. `--fix` and `fmt` without `--check` do not use stored results.

`check()`, `lint()`, and `format()` from `@stillwind/analysis/node` accept `cache: true` for the same behavior. A reused result has no `graph.modules`, `graph.batches`, or `graph.fixes`, and its `graph.dependencies` contains only unresolved and unsupported dependencies.
