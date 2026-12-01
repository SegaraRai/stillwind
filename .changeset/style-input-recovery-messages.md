---
"stillwind": minor
---

Lint messages for `style()` inputs that cannot compile now name a fix for the way the input is written. `invalid-style-input` tells you to store a `style()` result instead of a variable that holds utility text, to pass props and imported classes in a `class` field or with `style.forward()`, to write lookup tables in the call, to write complete utility names instead of joining text with `+` or a template, and to apply a keyframes declaration with a use. A style object key that names a variant without its final `:`, such as `hover`, now suggests `hover:`. A computed key with a ref that is not called with a variant, a `style` key, `invalid-rule-group-input`, `unverified-style-base`, and `invalid-style-composition` also name a fix. `unknown-utility` now suggests the canonical name of a utility that has another name in Stillwind, such as `text-ellipsis` for `overflow-ellipsis`, even when `prefer-canonical-utilities` is off.
