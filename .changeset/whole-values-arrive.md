---
"stillwind": patch
"@stillwind/cli": patch
---

Fix generated CSS that differed from Tailwind CSS 4.3.5:

- Two `@utility` definitions of one name no longer join into one broken declaration when a body does not end with a semicolon.
- `--theme()` in `@utility` bodies, and `--alpha()` and `--spacing()` in `@theme` tokens, are replaced instead of written to the output.
- `--theme(--color-red-500 / 0.5)` mixes 50% instead of 0.5%.
- `@keyframes` in `@theme inline` and `@theme reference` blocks, and keyframes that only an arbitrary value such as `animate-[spin_1s]` uses, are emitted.
- Tokens of `@theme reference` blocks have their value as the fallback of `var()`.
- `inset-shadow-*`, `drop-shadow-*`, and `text-shadow-*` colors apply the opacity that a shadow size utility sets.
- `color-mix()` colors in your own CSS and your own `@property` rules receive fallbacks for older browsers.
- `--text-*: initial` keeps `text-shadow-*` utilities, and `--spacing: initial` keeps utilities such as `p-px`.
- `--theme(--x, initial)` keeps its declaration, `@apply --mixin;` stays in the output, and `@apply` works in `@page` rules.
- `@import` accepts the `theme()`, `prefix()`, and `source()` modifiers, which it ignores, instead of failing.
