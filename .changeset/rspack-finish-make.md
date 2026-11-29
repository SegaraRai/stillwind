---
"@stillwind/integration": patch
---

`StillwindPlugin` from `@stillwind/integration/rspack` now works with Rspack 2.3.4 and later. These Rspack versions failed the build with a `compilation.rebuildModule()` error when the plugin wrote document CSS.
