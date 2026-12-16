---
"stillwind": patch
"@stillwind/cli": patch
---

Utilities that share a name prefix but set different properties no longer mix in the default `"authored"` utility order. `stillwind fmt`, `prefer-sorted-utilities`, the editor, and the generated CSS now group them by property, so `text-base text-red-100 text-sm text-xs` becomes `text-base text-sm text-xs text-red-100`. The same applies to families such as `border-*`, `bg-*`, `font-*`, and `stroke-*`.

Numbers in these names now sort by value, so `text-red-50` comes before `text-red-100`. When one `style()` call contains both, the utility that wins is now the same as in Tailwind CSS. Run `stillwind fmt` to update the order in your source files.
