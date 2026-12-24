---
"stillwind": patch
"@stillwind/cli": patch
---

More combinations of class names give the same result as Tailwind CSS 4.3.5:

- Two or more of `rotate-x-*`, `rotate-y-*`, `rotate-z-*`, and `skew-*` in one string no longer apply the transform several times.
- A larger breakpoint overrides a smaller one that has another variant. For example, `lg:p-8` now wins over `md:motion-safe:p-4` on wide screens, and `md:opacity-75` wins over `sm:max-lg:opacity-50`.
- `group-*` and `peer-*` after a variant with an ancestor or descendant selector, such as `[.dark_&]:group-hover:flex`, no longer depend on whether the group is inside or outside that ancestor.
- `group-*` and `peer-*` after a pseudo-element of an element with an attribute condition, such as `data-open:after:group-hover:opacity-50`, now compile and match.
- `in-[&>img]` tests a child of any element. Before, its CSS was not valid.
- `-m-0`, `-top-0`, `-inset-0`, `-scroll-m-0`, `-indent-0`, and similar class names set `0px`. Before, their CSS was not valid.
- `group-hover/[name]` and `peer-hover/[name]` are accepted and equal `group-hover/name` and `peer-hover/name`.

`@stillwind-format transform compose-space` is no longer part of the package stylesheet. If your own utilities rely on it to join several `transform` values, add the line to your stylesheet.
