# @stillwind/host

## 0.21.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.21.0
  - @stillwind/native@0.21.0
  - @stillwind/projection@0.21.0

## 0.20.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.2
  - @stillwind/native@0.20.2
  - @stillwind/projection@0.20.2

## 0.20.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.1
  - @stillwind/native@0.20.1
  - @stillwind/projection@0.20.1

## 0.20.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.0
  - @stillwind/native@0.20.0
  - @stillwind/projection@0.20.0

## 0.19.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.19.1
  - @stillwind/native@0.19.1
  - @stillwind/projection@0.19.1

## 0.19.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.19.0
  - @stillwind/native@0.19.0
  - @stillwind/projection@0.19.0

## 0.18.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.18.0
  - @stillwind/native@0.18.0
  - @stillwind/projection@0.18.0

## 0.17.3

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.3
  - @stillwind/native@0.17.3
  - @stillwind/projection@0.17.3

## 0.17.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.2
  - @stillwind/native@0.17.2
  - @stillwind/projection@0.17.2

## 0.17.1

### Patch Changes

- Windows builds can reuse a project across client and server compilations when the bundler uses different path separators or drive letter casing for the same file.

- Updated dependencies:
  - @stillwind/config@0.17.1
  - @stillwind/native@0.17.1
  - @stillwind/projection@0.17.1

## 0.17.0

### Minor Changes

- Browser projects now take type facts from the TypeScript 7.1.2 checker, the same checker that Node projects use through tsrs, instead of from TypeScript 6. The checker runs in the experimental TypeScript WebAssembly reactor, so the web version of the VS Code extension downloads about 10 MB more when it first checks types. `BrowserTypeFactsService` queries now return promises. `BrowserProject` and `BrowserAnalysisWorkspace` accept a `typescript` option that loads the reactor. Without that option, browser type facts need the `@typescript/typescript-wasip1-wasm` and `typescript` packages, both at version 7.1.2. The standard library declarations no longer need to be in the virtual files.

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.0
  - @stillwind/native@0.17.0
  - @stillwind/projection@0.17.0

## 0.16.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.16.0
  - @stillwind/native@0.16.0
  - @stillwind/projection@0.16.0

## 0.15.5

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.5
  - @stillwind/native@0.15.5
  - @stillwind/projection@0.15.5

## 0.15.4

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.4
  - @stillwind/native@0.15.4
  - @stillwind/projection@0.15.4

## 0.15.3

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.3
  - @stillwind/native@0.15.3
  - @stillwind/projection@0.15.3

## 0.15.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.2
  - @stillwind/native@0.15.2
  - @stillwind/projection@0.15.2

## 0.15.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.1
  - @stillwind/native@0.15.1
  - @stillwind/projection@0.15.1

## 0.15.0

### Patch Changes

- `@stillwind/host` now includes `TAILWINDCSS-MIT-LICENSE`, the license of the Tailwind CSS code that it uses to run Tailwind CSS plugins.

- Updated dependencies:
  - @stillwind/config@0.15.0
  - @stillwind/native@0.15.0
  - @stillwind/projection@0.15.0

## 0.14.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.14.0
  - @stillwind/native@0.14.0
  - @stillwind/projection@0.14.0

## 0.13.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.13.0
  - @stillwind/native@0.13.0
  - @stillwind/projection@0.13.0

## 0.12.0

### Minor Changes

- `stillwind utilities` and `stillwind variants` now accept `--names-only` to list matching names without formatting CSS previews. Pattern searches in `stillwind utilities` now also include placeholder patterns for functional utilities' non-enumerable domains, such as `p-<number>` and `p-[<length-percentage>]` (`kind: "pattern"` in JSON). `stillwind theme` now includes resolved values for tokens that reference other theme variables (`resolvedValue` in JSON, and inline comments in text output).

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.12.0
  - @stillwind/native@0.12.0
  - @stillwind/projection@0.12.0

## 0.11.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.11.0
  - @stillwind/native@0.11.0
  - @stillwind/projection@0.11.0

## 0.10.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.10.1
  - @stillwind/native@0.10.1
  - @stillwind/projection@0.10.1

## 0.10.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.10.0
  - @stillwind/native@0.10.0
  - @stillwind/projection@0.10.0

## 0.9.0

### Minor Changes

- Vite builds and development servers now run TypeScript type collection once for all environments, such as client and SSR, while the environments resolve imports of source files to the same files. This shortens builds and the first page load. Packages may resolve differently, for example when SSR externalizes them. An environment that resolves an import of a source file differently continues with its own type collection.

  Hosts that share a `CompilationProject` can set `resolverDomain` on `CompilerHost` to name their resolver. When another domain resolves an import of a source file differently, preparation and compilation reject with `ResolutionMismatchError`. Prepared import links no longer point the checker at package runtime files, so the checker resolves package types itself.

- Generated utility class names now stay the same when an edit elsewhere in the module moves the `style()` call. A class name also no longer changes when only the generated name of an imported ref or container changes.

  The `utilityClass` and `viewTransitionSlot` naming callbacks now receive `path` and `ordinal` instead of `call`. `path` lists the names of the declarations that enclose the `style()` call, from the outermost to the innermost, and `ordinal` counts the earlier calls of the module with the same path.

- Generated names of refs, anchors, containers, keyframes, and view transitions now stay the same when an edit elsewhere in the module moves the declaration. Type facts of consumers also stay the same, so such an edit in a dependency no longer changes the types that its consumers see.

  Naming callbacks for these names now receive `path` and `ordinal` instead of `start` and `end`. `path` lists the names of the declarations that enclose the declaration, from the outermost to the innermost. `ordinal` counts the earlier declarations of the module with the same kind, path, and binding name. Composition identities and asset identities in compilation results carry `path` and `ordinal` instead of byte offsets.

### Patch Changes

- Compile modules that import one style from a module whose other styles compose bases from further modules. These builds no longer fail with `SW11003: style base producer is unavailable` or with an undetermined declaration identity.

- Apply edits of keyframes and view-transition declarations without compiling the modules that use them again. The document stylesheet now takes these declarations from the module that declares them.

- Accept modern CSS length units in typed Tailwind plugins and preserve DEFAULT entries when reading theme namespaces.

- Updated dependencies:
  - @stillwind/config@0.9.0
  - @stillwind/native@0.9.0
  - @stillwind/projection@0.9.0

## 0.8.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.8.0
  - @stillwind/native@0.8.0
  - @stillwind/projection@0.8.0

## 0.7.0

### Patch Changes

- The npm package page now shows that each package includes TypeScript declarations. Packages without a root JavaScript entry declare an empty root module, so TypeScript setups that ignore `exports` report a missing export instead of resolving unrelated types.

- Updated dependencies:
  - @stillwind/config@0.7.0
  - @stillwind/native@0.7.0
  - @stillwind/projection@0.7.0

## 0.6.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.6.0
  - @stillwind/native@0.6.0
  - @stillwind/projection@0.6.0

## 0.5.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.5.0
  - @stillwind/native@0.5.0
  - @stillwind/projection@0.5.0

## 0.4.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.4.1
  - @stillwind/native@0.4.1
  - @stillwind/projection@0.4.1

## 0.4.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.4.0
  - @stillwind/native@0.4.0
  - @stillwind/projection@0.4.0

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.3.0
  - @stillwind/native@0.3.0
  - @stillwind/projection@0.3.0

## 0.2.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.2.0
  - @stillwind/native@0.2.0
  - @stillwind/projection@0.2.0

## 0.1.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.1.0
  - @stillwind/native@0.1.0
  - @stillwind/projection@0.1.0
