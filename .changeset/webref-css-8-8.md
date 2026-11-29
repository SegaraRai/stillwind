---
"stillwind": patch
---

Stillwind now uses the CSS property data of `@webref/css` 8.8.0 instead of 8.7.8. Stillwind reads this data to know which CSS properties exist and which longhands a shorthand sets, so it decides with this data which declarations compete when styles are combined.

The update adds these properties: `environment`, `environment-intensity`, `environment-map`, `environment-rotate`, `front-limit`, `inset-back`, `inset-bottom`, `inset-front`, `inset-left`, `inset-right`, `inset-top`, `overscroll-container-type`, `portal-action`, `portal-stage`, `portal-transform`, `position-context`, `spatial`, `text-autospace-size`, `z-align-items`, and `z-align-self`. For example, `inset-top` now competes with `top`.
