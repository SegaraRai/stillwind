---
"stillwind": minor
---

`style.recipe()` now accepts the configuration as its only argument, with the base styles in a `base` field, as in tailwind-variants: `style.recipe({ base: "rounded", variants: { … } })`. With `slots`, `base` adds styles to the `base` slot. Previously the compiler read such an object as the base and reported an unrelated `invalid-recipe-input` finding. A configuration that follows a separate base argument cannot have `base`: `invalid-recipe-config` reports it, and TypeScript rejects it.
