---
"stillwind": patch
---

`space-x-*` and `space-y-*` with a custom property, such as `space-x-(--gap)` or `space-y-[var(--gap)]`, now add the margin on one side of each child, and `space-x-reverse` and `space-y-reverse` move it to the other side, as in Tailwind CSS. Before, both sides received the margin, and the reverse utilities had no effect.
