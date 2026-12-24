---
"stillwind": minor
"@stillwind/cli": minor
---

Tailwind CSS v3 configurations and plugins work in more cases.

- `theme.screens` accepts `{ min }`, `{ max }`, `{ raw }`, and lists, and `theme.aria`, `theme.data`, and `theme.supports` define their variants. Before, `aria-polite` tested `aria-polite="true"` instead of the configured condition.
- When `theme.screens` replaces the default screens, variants such as `md` keep their media query.
- A list in `theme.dropShadow` gives one `drop-shadow()` for each shadow instead of invalid CSS.
- Rules in which a plugin repeats the class of its own utility apply under variants and for `matchUtilities()`. With `@tailwindcss/typography`, `lg:prose-xl` now also sets the margins of the first and last child.
- Container sizes no longer work as variants without `@`. `xs:flex` and `3xs:flex` were container queries, and are now unknown variants, as in Tailwind CSS. Write `@xs:flex`, or define `--breakpoint-xs`.
