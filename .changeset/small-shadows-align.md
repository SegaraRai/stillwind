---
"stillwind": minor
"@stillwind/cli": minor
---

More class names and stylesheets give the same CSS as Tailwind CSS 4.3.5.

New class names:

- `filter`, `filter-[...]`, `backdrop-filter`, `backdrop-filter-none`, `backdrop-filter-[...]`, `transform-[...]`, `@container-size`, `@container-size/<name>`, `@container-normal/<name>`, `bg-left-top`, `object-left-top`, `decoration-slice`, and `decoration-clone`.
- Arbitrary values in `rotate-x-*`, `rotate-y-*`, `rotate-z-*`, `scale-x-*`, `scale-y-*`, `-order-*`, `-bg-linear-*`, and `-hue-rotate-*`.
- Decimal ratios such as `aspect-8.5/11`, arbitrary interpolation modifiers such as `bg-linear-45/[in_hsl]`, and `text-[13px]/none`.
- More type hints, such as `bg-[length:120px_120px]`, `outline-[number:3]`, and `font-[generic-name:ui-serif]`.

Changed CSS:

- `skew-[...]`, `divide-x-[...]`, and `divide-y-[...]` combine with other transforms and with `divide-x-reverse`.
- Each shadow of a `drop-shadow-*` list becomes its own `drop-shadow()`, and `drop-shadow/25` works.
- Shadow colors with an opacity that contain a variable receive a fallback for older browsers.
- A theme token takes the place of a built-in utility with the same name, such as `--radius-full` for `rounded-full`.
- The declarations of a variant no longer depend on the variants after it. `before:hover:flex` sets `content` also without hover, and `before:if(--open):flex` creates an empty `::before` also when the condition does not hold. Write `if(--open):before:flex` to create it only under the condition.
- `has-[&>img]` tests a child of a descendant, as `:has(*>img)`.
- `@custom-variant` accepts declarations beside nested rules, and `@apply --one --two;` stays in the output.
- `--spacing(0px)` gives `0px`, `--spacing(1px)` gives the spacing scale, and `[color:red]/half` uses `--opacity-half`.

Class names that no longer match, because Tailwind rejects them too:

- Modifiers without an effect, such as `h-full/foo`, `max-lg/foo:flex`, and `nth-3/foo:flex`.
- Bare numbers in another spelling, such as `px-.75`, `px-2.50`, `px-0.375`, and `nth--3:flex`, and fractions of `grow-*` and `shrink-*`, such as `grow-1.5`. Write `px-[0.375rem]` or `grow-[1.5]` instead.
- A `@utility name-*` that does not read `--value()`.
