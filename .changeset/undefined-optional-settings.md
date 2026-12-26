---
"stillwind": patch
"@stillwind/integration": patch
"@stillwind/plugin-iconify": patch
---

Projects that enable the TypeScript option `exactOptionalPropertyTypes` can pass `undefined` for optional settings in `stillwind.config.ts` and in the options of the build integrations and `@stillwind/plugin-iconify`, as in `important: production ? "#app" : undefined`. An `undefined` setting has the same effect as an omitted one. In these projects, webpack and Rspack configurations also accept `StillwindPlugin` without a type error.

The functions in `naming` can return `undefined` to keep the default name without a type error. `withStillwind` from `@stillwind/integration/next` and `stillwindRules` from `@stillwind/integration/turbopack` omit `undefined` settings from the loader options, because Next.js rejects options that contain them.
