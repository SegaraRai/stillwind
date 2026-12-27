---
"stillwind": patch
---

`prefer-typed-variables` reports a custom property only when a type hint can change the CSS of the utility. It no longer reports utilities such as `col-start-(--start)`, `row-end-(--end)`, `columns-(--columns)`, or `tab-(--size)`, whose type hints all give the same CSS. Before, its fix changed `col-start-(--start)` to `col-start-(integer:--start)`, although the property can also hold a value such as `span 2`.

Messages about arbitrary values that contain nested brackets, such as `bg-[foo-[b]]`, now point at the complete value.
