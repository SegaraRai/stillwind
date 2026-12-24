---
"stillwind": patch
"@stillwind/cli": patch
---

The `incompatible-property-value` lint rule no longer reports arbitrary values with several shadows, such as `shadow-[0_1px_red,0_2px_blue]` and `inset-shadow-[0_1px_red,0_2px]/25`. The `shadow` type hint also accepts such a list, as in `shadow-[shadow:0_1px_red,0_2px_blue]`.
