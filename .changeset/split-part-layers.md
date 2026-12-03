---
"@stillwind/integration": minor
---

With `emission: "split"`, styles no longer depend on the order in which the framework links the split stylesheets. This also holds for server-rendered HTML before JavaScript runs. Each stylesheet places its rules in its own sublayers of the cascade layer that contains `@stillwind-slot utilities;`, grouped by importance and specificity, and the first shared stylesheet declares the order of the sublayers. A more specific rule, such as a `hover:` variant, still wins over a less specific rule from a later stylesheet. Development output uses the same sublayers.

Split emission now requires `@stillwind-slot utilities;` inside a named cascade layer, as the `stillwind` stylesheet places it in `utilities`. Otherwise the build fails with SW14009. A layer that the stylesheet declares inside that layer fails the build with SW14010. Rules that other stylesheets write directly in the same layer now win over every split stylesheet, so give Stillwind a layer that no other stylesheet writes to.
