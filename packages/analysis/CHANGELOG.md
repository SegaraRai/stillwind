# @stillwind/analysis

## 0.21.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.21.0
  - @stillwind/host@0.21.0
  - @stillwind/native@0.21.0

## 0.20.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.2
  - @stillwind/host@0.20.2
  - @stillwind/native@0.20.2

## 0.20.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.1
  - @stillwind/host@0.20.1
  - @stillwind/native@0.20.1

## 0.20.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.0
  - @stillwind/host@0.20.0
  - @stillwind/native@0.20.0

## 0.19.1

### Patch Changes

- `SourceFormatter` and the Prettier plugin format consecutive files faster. They keep the analyzed project and read only the files that changed on disk. They load the configuration again when the configuration file or a file that it imports changes. An added project that matches a glob in `projects` takes effect in a new process. In a large SvelteKit application, each file after the first takes about 0.5 seconds instead of 3 seconds.

- Updated dependencies:
  - @stillwind/config@0.19.1
  - @stillwind/host@0.19.1
  - @stillwind/native@0.19.1

## 0.19.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.19.0
  - @stillwind/host@0.19.0
  - @stillwind/native@0.19.0

## 0.18.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.18.0
  - @stillwind/host@0.18.0
  - @stillwind/native@0.18.0

## 0.17.3

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.3
  - @stillwind/host@0.17.3
  - @stillwind/native@0.17.3

## 0.17.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.2
  - @stillwind/host@0.17.2
  - @stillwind/native@0.17.2

## 0.17.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.1
  - @stillwind/host@0.17.1
  - @stillwind/native@0.17.1

## 0.17.0

### Minor Changes

- Browser projects now take type facts from the TypeScript 7.1.2 checker, the same checker that Node projects use through tsrs, instead of from TypeScript 6. The checker runs in the experimental TypeScript WebAssembly reactor, so the web version of the VS Code extension downloads about 10 MB more when it first checks types. `BrowserTypeFactsService` queries now return promises. `BrowserProject` and `BrowserAnalysisWorkspace` accept a `typescript` option that loads the reactor. Without that option, browser type facts need the `@typescript/typescript-wasip1-wasm` and `typescript` packages, both at version 7.1.2. The standard library declarations no longer need to be in the virtual files.

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.0
  - @stillwind/host@0.17.0
  - @stillwind/native@0.17.0

## 0.16.0

### Minor Changes

- `stillwind check`, `stillwind lint`, and `stillwind fmt --check` now store the result of each file in `node_modules/.cache/stillwind` and reuse it in later runs while the file, the source files that it imports, the configuration, the stylesheets, and the TypeScript inputs stay the same. A repeated check of a 230-file SvelteKit project takes about 2 seconds instead of 9. Pass `--no-cache` to analyze every file. `--fix` and `fmt` without `--check` do not use stored results.

  `check()`, `lint()`, and `format()` from `@stillwind/analysis/node` accept `cache: true` for the same behavior. A reused result has no `graph.modules`, `graph.batches`, or `graph.fixes`, and its `graph.dependencies` contains only unresolved and unsupported dependencies.

### Patch Changes

- `stillwind check`, `stillwind lint`, and `stillwind fmt` no longer fail with `RangeError: Invalid string length` and `Stillwind analysis worker closed` on large projects. Each import that analysis follows now appears once in `graph.dependencies`.

  In the results of `check()`, `lint()`, `format()`, and `inspect()` from `@stillwind/analysis/node`, `graph` no longer contains `modules`, `batches`, or `fixes`, and `graph.sources` contains only the sources that `graph.unverified` names. Read findings from `reports`.

- `stillwind check`, `stillwind lint`, and `stillwind fmt` now analyze all files of a project together, so a module that many files import is checked and compiled once instead of once for each importer. A 230-file SvelteKit project that took 29 seconds now takes about 9 seconds. The findings and the sorted output stay the same.

- Updated dependencies:
  - @stillwind/config@0.16.0
  - @stillwind/host@0.16.0
  - @stillwind/native@0.16.0

## 0.15.5

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.5
  - @stillwind/host@0.15.5
  - @stillwind/native@0.15.5

## 0.15.4

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.4
  - @stillwind/host@0.15.4
  - @stillwind/native@0.15.4

## 0.15.3

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.3
  - @stillwind/host@0.15.3
  - @stillwind/native@0.15.3

## 0.15.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.2
  - @stillwind/host@0.15.2
  - @stillwind/native@0.15.2

## 0.15.1

### Patch Changes

- `stillwind lint` and `stillwind fmt` finish sooner, especially in projects with many source files. The analysis reuses import resolutions, type-checker results, and editor previews between the files of one run, and renders previews only for requests that show them. Loading a CSS graph with `@plugin` statements or a Tailwind CSS configuration is also faster, which shortens builds, development server startup, and the first editor analysis. Diagnostics, fixes, and formatting output are unchanged.

- Updated dependencies:
  - @stillwind/config@0.15.1
  - @stillwind/host@0.15.1
  - @stillwind/native@0.15.1

## 0.15.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.0
  - @stillwind/host@0.15.0
  - @stillwind/native@0.15.0

## 0.14.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.14.0
  - @stillwind/host@0.14.0
  - @stillwind/native@0.14.0

## 0.13.0

### Minor Changes

- `stillwind lint`, `fmt`, and `check` now analyze the projects of a configuration in parallel worker processes, so a configuration that lists several projects, such as a monorepo root, finishes sooner. Projects that share a target file are still analyzed together in one process. `lint`, `format`, and `check` in `@stillwind/analysis` accept a `concurrency` option that sets the maximum number of worker processes. By default, the maximum is half of the available parallelism.

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.13.0
  - @stillwind/host@0.13.0
  - @stillwind/native@0.13.0

## 0.12.0

### Minor Changes

- Added `stillwind check` and `stillwind check --fix` to run lint checks and utility sorting in a single analysis pass. `stillwind check` reports lint findings and files that need sorting without saving, and exits with `1` when errors or unsorted files remain. `stillwind check --fix` applies converged automatic fixes and utility sorting, saves changed files, and reports findings for the final sources. `@stillwind/analysis/node` exports the corresponding `check()` function, and `stillwind`'s agent instructions now recommend `stillwind check --fix`.

- Added `stillwind info` (and `info()` in `@stillwind/analysis/node`) to report each project's resolved root, stylesheet path, target and exclude globs, matched file count, registered plugins, sorting and `typeFacts` settings, and active lint rules in text or JSON format without compiling source files.

- Diagnostic actions in CLI output now distinguish automatic fixes from manual suggestions (`actions[].autofix`, `summary.autofixable`, and `(autofix)` / `(suggestion)` labels in text output), and the `--fix` hint is shown only when automatic fixes are available. `stillwind inspect` now explains why no previews were returned (`emptyReason`: `no-styles`, `line-out-of-range`, `column-out-of-range`, or `no-match-at-position`). Uncompiled runtime placeholder errors for every `style.*` macro now include guidance on build integration ordering and `docs/integrations.md`.

- Added project-scoped `hooks` (`defineHook` and `AnalysisHook` from `stillwind/config` and `@stillwind/config`) for in-memory formatting in `stillwind fmt` and `stillwind check`. Hooks support `setup`, `teardown`, and per-file `format` callbacks so formatters such as Oxfmt run after Stillwind utility sorting in one pass, including `--check`. `stillwind info` now also lists configured hook names.

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.12.0
  - @stillwind/host@0.12.0
  - @stillwind/native@0.12.0

## 0.11.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.11.0
  - @stillwind/host@0.11.0
  - @stillwind/native@0.11.0

## 0.10.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.10.1
  - @stillwind/host@0.10.1
  - @stillwind/native@0.10.1

## 0.10.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.10.0
  - @stillwind/host@0.10.0
  - @stillwind/native@0.10.0

## 0.9.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.9.0
  - @stillwind/host@0.9.0
  - @stillwind/native@0.9.0

## 0.8.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.8.0
  - @stillwind/host@0.8.0
  - @stillwind/native@0.8.0

## 0.7.0

### Patch Changes

- The npm package page now shows that each package includes TypeScript declarations. Packages without a root JavaScript entry declare an empty root module, so TypeScript setups that ignore `exports` report a missing export instead of resolving unrelated types.

- Updated dependencies:
  - @stillwind/config@0.7.0
  - @stillwind/host@0.7.0
  - @stillwind/native@0.7.0

## 0.6.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.6.0
  - @stillwind/host@0.6.0
  - @stillwind/native@0.6.0

## 0.5.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.5.0
  - @stillwind/host@0.5.0
  - @stillwind/native@0.5.0

## 0.4.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.4.1
  - @stillwind/host@0.4.1
  - @stillwind/native@0.4.1

## 0.4.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.4.0
  - @stillwind/host@0.4.0
  - @stillwind/native@0.4.0

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.3.0
  - @stillwind/host@0.3.0
  - @stillwind/native@0.3.0

## 0.2.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.2.0
  - @stillwind/host@0.2.0
  - @stillwind/native@0.2.0

## 0.1.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.1.0
  - @stillwind/host@0.1.0
  - @stillwind/native@0.1.0
