---
"stillwind": patch
"@stillwind/cli": patch
---

`incompatible-property-value` now accepts `anchor()` and `anchor-size()` in arbitrary values where CSS Anchor Positioning allows them, also inside math functions. For example, `w-[anchor-size(width)]`, `ms-[anchor-size(inline)]`, `top-[anchor(bottom)]`, and `max-h-[calc(anchor-size(height)_-_1rem)]` are no longer reported. `anchor()` is accepted in inset properties, and `anchor-size()` in sizing, inset, and margin properties. Other properties, such as `padding`, still report these functions, and so do calls with invalid arguments.
