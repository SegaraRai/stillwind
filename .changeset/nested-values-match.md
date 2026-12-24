---
"stillwind": patch
"@stillwind/cli": patch
---

A `@utility` with nested rules now matches the same class names as in Tailwind CSS 4.3.5. One matching `--value()` anywhere in the body is sufficient, and the other declarations that do not match are left out:

- With `@utility box-* { width: --value(integer); &:hover { line-height: --modifier(integer); } }`, `box-3` sets the width. Before, it was an unknown utility. `box-3/4` also works when the outer declaration reads the modifier and the nested rule reads the value.
- With `@utility box-* { color: red; @media print { width: --value(integer); } }`, `box-foo` no longer matches. Before, it set the color.
