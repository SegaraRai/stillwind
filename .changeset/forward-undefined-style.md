---
"stillwind": patch
---

`style.forward()` accepts `false` and `undefined` for `style`. Vue components can forward their props without a type error or a development error when `style` is `false`. In projects that enable the TypeScript option `exactOptionalPropertyTypes`, you can pass optional props directly, as in `style.forward({ className, style })`.
