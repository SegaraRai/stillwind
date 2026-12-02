---
"@stillwind/integration": patch
---

With `emission: "split"`, the browser no longer loads a split stylesheet twice when the framework has already added a link for it. This affects SvelteKit, Nuxt, TanStack Start, React Router, and SolidStart. Stillwind now uses the framework's link and moves it into the cascade order of `stillwind-manifest.json`. A route stylesheet that the framework adds after the shared stylesheets, during the first load or during client navigation, also takes its manifest position.
