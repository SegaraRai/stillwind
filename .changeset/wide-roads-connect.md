---
"stillwind": minor
"@stillwind/cli": minor
---

Remote stylesheets, Tailwind plugins, and `@utility` types now work as in Tailwind CSS 4.3.5.

Fixed:

- `@import url("https://...")`, such as an import of Google Fonts, stays in the generated CSS. Before, it was removed with a warning.
- `matchUtilities()` and `matchVariant()` of plugins in the `tailwind.plugins` field of the project define their utilities and variants.
- In plugins and configurations, `theme("fontSize.base")` returns the size with its line height, `theme("fontSize.base[1].lineHeight")` works, and tokens with escaped names such as `--width-1\/2` replace the default values.
- A plugin from `plugin.withOptions()` receives its default options when `@plugin` has none.
- When a plugin registers `foo-bar` with `addUtilities()` and `foo-*` with `matchUtilities()`, `foo-bar` has the declarations of both.
- `--theme(--x inline, fallback)` uses the fallback when the value of `--x` is `initial`.
- A variant that uses `&` twice, such as `(&:checked + &)`, works inside `group-*`, `peer-*`, and `has-*`.
- `@media theme(...)` and an unknown function in the conditions of an `@import` no longer stop the whole stylesheet from compiling.

Changed:

- A `@utility` accepts only the types that `--value()` lists. With `--value([integer])`, `name-[1px]` and `name-(--x)` no longer match. Write `name-(integer:--x)`, or add `[*]` to accept every value. `--value(--color-*)` accepts only tokens; add `[color]` for arbitrary colors.
