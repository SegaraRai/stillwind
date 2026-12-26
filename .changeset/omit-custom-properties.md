---
"stillwind": minor
---

Custom properties in `style()` and `style.recipe()` accept `null` and `undefined`, which do not set the property. You can pass an optional value directly, as in `style("w-(--size)", { "--size": size })`. When a later input omits a property, the value of an earlier input stays. An omitted property can inherit a value from an ancestor, so pass `false` to use the fallback of `var()` in any case.

In development, a custom property with the value `NaN` now throws an error, because it usually comes from a failed calculation.
