# @stillwind/config

## 0.21.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.21.0
  - @stillwind/projection@0.21.0

## 0.20.2

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.20.2
  - @stillwind/projection@0.20.2

## 0.20.1

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.20.1
  - @stillwind/projection@0.20.1

## 0.20.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.20.0
  - @stillwind/projection@0.20.0

## 0.19.1

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.19.1
  - @stillwind/projection@0.19.1

## 0.19.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.19.0
  - @stillwind/projection@0.19.0

## 0.18.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.18.0
  - @stillwind/projection@0.18.0

## 0.17.3

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.17.3
  - @stillwind/projection@0.17.3

## 0.17.2

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.17.2
  - @stillwind/projection@0.17.2

## 0.17.1

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.17.1
  - @stillwind/projection@0.17.1

## 0.17.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.17.0
  - @stillwind/projection@0.17.0

## 0.16.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.16.0
  - @stillwind/projection@0.16.0

## 0.15.5

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.15.5
  - @stillwind/projection@0.15.5

## 0.15.4

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.15.4
  - @stillwind/projection@0.15.4

## 0.15.3

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.15.3
  - @stillwind/projection@0.15.3

## 0.15.2

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.15.2
  - @stillwind/projection@0.15.2

## 0.15.1

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.15.1
  - @stillwind/projection@0.15.1

## 0.15.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.15.0
  - @stillwind/projection@0.15.0

## 0.14.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.14.0
  - @stillwind/projection@0.14.0

## 0.13.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.13.0
  - @stillwind/projection@0.13.0

## 0.12.0

### Minor Changes

- Added project-scoped `hooks` (`defineHook` and `AnalysisHook` from `stillwind/config` and `@stillwind/config`) for in-memory formatting in `stillwind fmt` and `stillwind check`. Hooks support `setup`, `teardown`, and per-file `format` callbacks so formatters such as Oxfmt run after Stillwind utility sorting in one pass, including `--check`. `stillwind info` now also lists configured hook names.

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.12.0
  - @stillwind/projection@0.12.0

## 0.11.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.11.0
  - @stillwind/projection@0.11.0

## 0.10.1

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.10.1
  - @stillwind/projection@0.10.1

## 0.10.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.10.0
  - @stillwind/projection@0.10.0

## 0.9.0

### Minor Changes

- Enumerate the target files of a project with `listProjectFiles` from `@stillwind/config/node`. `resolveIntegrationConfig` now also returns the `scope` of the selected project, which holds its root and its `files` and `exclude` globs.

- Generated utility class names now stay the same when an edit elsewhere in the module moves the `style()` call. A class name also no longer changes when only the generated name of an imported ref or container changes.

  The `utilityClass` and `viewTransitionSlot` naming callbacks now receive `path` and `ordinal` instead of `call`. `path` lists the names of the declarations that enclose the `style()` call, from the outermost to the innermost, and `ordinal` counts the earlier calls of the module with the same path.

- Generated names of refs, anchors, containers, keyframes, and view transitions now stay the same when an edit elsewhere in the module moves the declaration. Type facts of consumers also stay the same, so such an edit in a dependency no longer changes the types that its consumers see.

  Naming callbacks for these names now receive `path` and `ordinal` instead of `start` and `end`. `path` lists the names of the declarations that enclose the declaration, from the outermost to the innermost. `ordinal` counts the earlier declarations of the module with the same kind, path, and binding name. Composition identities and asset identities in compilation results carry `path` and `ordinal` instead of byte offsets.

### Patch Changes

- Each published npm package and the VS Code extension now include `CHANGELOG.md`, so you can read the release notes of the installed version in `node_modules` or on the extension page.

- Updated dependencies:
  - @stillwind/native@0.9.0
  - @stillwind/projection@0.9.0

## 0.8.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.8.0
  - @stillwind/projection@0.8.0

## 0.7.0

### Patch Changes

- The npm package page now shows that each package includes TypeScript declarations. Packages without a root JavaScript entry declare an empty root module, so TypeScript setups that ignore `exports` report a missing export instead of resolving unrelated types.

- Updated dependencies:
  - @stillwind/native@0.7.0
  - @stillwind/projection@0.7.0

## 0.6.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.6.0
  - @stillwind/projection@0.6.0

## 0.5.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.5.0
  - @stillwind/projection@0.5.0

## 0.4.1

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.4.1
  - @stillwind/projection@0.4.1

## 0.4.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.4.0
  - @stillwind/projection@0.4.0

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.3.0
  - @stillwind/projection@0.3.0

## 0.2.0

### Minor Changes

- Reference configuration files, directories, and globs from `projects`, so each package in a monorepo can keep its own `stillwind.config.ts`.

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.2.0
  - @stillwind/projection@0.2.0

## 0.1.0

### Patch Changes

- Updated dependencies:
  - @stillwind/native@0.1.0
  - @stillwind/projection@0.1.0
