# @stillwind/plugin-iconify

## 0.21.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.21.0

## 0.20.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.2

## 0.20.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.1

## 0.20.0

### Patch Changes

- Projects that enable the TypeScript option `exactOptionalPropertyTypes` can pass `undefined` for optional settings in `stillwind.config.ts` and in the options of the build integrations and `@stillwind/plugin-iconify`, as in `important: production ? "#app" : undefined`. An `undefined` setting has the same effect as an omitted one. In these projects, webpack and Rspack configurations also accept `StillwindPlugin` without a type error.

  The functions in `naming` can return `undefined` to keep the default name without a type error. `withStillwind` from `@stillwind/integration/next` and `stillwindRules` from `@stillwind/integration/turbopack` omit `undefined` settings from the loader options, because Next.js rejects options that contain them.

- Updated dependencies:
  - @stillwind/config@0.20.0

## 0.19.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.19.1

## 0.19.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.19.0

## 0.18.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.18.0

## 0.17.3

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.3

## 0.17.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.2

## 0.17.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.1

## 0.17.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.0

## 0.16.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.16.0

## 0.15.5

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.5

## 0.15.4

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.4

## 0.15.3

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.3

## 0.15.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.2

## 0.15.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.1

## 0.15.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.0

## 0.14.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.14.0

## 0.13.0

### Patch Changes

- Plugin utilities, such as Iconify icons, are now defined for the candidates that style inputs use, instead of for candidate-like text anywhere in a module. An icon is no longer reported as `unknown-utility` when the same file contains a quote inside a regular expression literal, such as `/["']/`. Comments and unrelated strings no longer make the plugin define utilities.

- Updated dependencies:
  - @stillwind/config@0.13.0

## 0.12.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.12.0

## 0.11.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.11.0

## 0.10.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.10.1

## 0.10.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.10.0

## 0.9.0

### Patch Changes

- Each published npm package and the VS Code extension now include `CHANGELOG.md`, so you can read the release notes of the installed version in `node_modules` or on the extension page.

- Updated dependencies:
  - @stillwind/config@0.9.0

## 0.8.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.8.0

## 0.7.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.7.0

## 0.6.0

### Patch Changes

- The packages now have npm keywords, so the npm search, the Astro integrations library, and other directories that read `keywords` can find them by the frameworks, build tools, and editors that they support. Each package description now states what the package does and which tools it supports.

- Updated dependencies:
  - @stillwind/config@0.6.0

## 0.5.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.5.0

## 0.4.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.4.1

## 0.4.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.4.0

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.3.0

## 0.2.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.2.0

## 0.1.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.1.0
