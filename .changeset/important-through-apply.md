---
"stillwind": patch
---

`!` on a `@utility` now also applies to the utilities that its body adds with `@apply`, as in Tailwind CSS. For example, `heading-row!` makes the margin of `@apply mb-4` in `heading-row` `!important`. Before, only the declarations written directly in the definition received `!important`. The `important: true` setting of a Tailwind configuration has the same effect on generated classes. These declarations can now override styles that they did not override before.

`no-important` also reports `!` on a utility whose definition contains only `@apply`.
