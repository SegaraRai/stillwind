---
"@stillwind/integration": minor
"stillwind": minor
---

Vite builds now emit Stillwind stylesheets only from the client environment, which plans them for the whole application, including the producers that server environments render, so server-rendered pages and client chunks load the same stylesheets instead of two versions of them. Server code can import the final manifest from `virtual:stillwind/manifest` and declare its type with `/// <reference types="@stillwind/integration/manifest" />`. This works when the framework builds the server first, as SvelteKit and Astro do, and all environments build in one process. A server producer that the build finds only after the client has planned the stylesheets has no styles, and the build warns about it. `stillwind-manifest.json` now uses version 2, whose `modules` keys are source paths relative to the project root without bundler queries, so `stylesheetLinks` from `stillwind/css` selects a file and all of its query copies by its path.
