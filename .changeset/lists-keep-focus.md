---
"stillwind": patch
"@stillwind/cli": patch
---

Fix more generated CSS that differed from Tailwind CSS 4.3.5:

- A variant after a `@custom-variant` with a selector list applies to every selector of the list. With `(&:not(:hover), &:not(:active))`, `cant-hover:focus:underline` no longer underlines an element without focus.
- `@apply my-utility!` also makes the declarations of the utilities that `my-utility` applies important.
- `--color-\*: initial` resets a namespace, and `--value(--tab-size-\*)` and `--value([\*])` work, so formatters can escape the wildcard.
- An `--animate-*` token keeps all `@keyframes` rules that its value names, also in a list of animations or after the duration.
- `inset-shadow-[...]/25` keeps its inset shadow, and each shadow of an arbitrary list is inset.
- Arbitrary shadows accept a variable as color, as in `shadow-[0_1px_var(--x)]`, and shadows without a color use `currentcolor`.
- Arbitrary values with a variable inside a function set the property that the function fits. `text-[clamp(1rem,var(--x),3rem)]` sets the font size instead of the color.
- `mask-[cover]` sets the mask size, `mask-[50%]` sets the mask position, `inset-ring-[2px]` sets the ring width, and `ring-offset-(--x)` sets the color. `mask-linear-[...]`, `mask-radial-[...]`, `mask-conic-[...]`, and `mask-radial-at-[...]` combine with the mask stop utilities.
