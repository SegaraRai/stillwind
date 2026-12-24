---
"stillwind": patch
"@stillwind/cli": patch
---

`space-x-reverse`, `space-y-reverse`, `divide-x-reverse`, and `divide-y-reverse` now work in the same string as the utility that they reverse, such as `style("space-x-4 space-x-reverse")`. Before, they had an effect only with `utilityOrder: "tailwind"` or under a JavaScript condition.

The `conflicting-utilities` lint rule no longer reports these pairs, or a size and a color of `drop-shadow-*`, such as `drop-shadow-lg drop-shadow-red-500`. It also accepts your own utilities that only set a custom property that the other utility reads, as long as their CSS comes later.
