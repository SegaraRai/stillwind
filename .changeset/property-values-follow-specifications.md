---
"stillwind": patch
"@stillwind/cli": patch
---

`incompatible-property-value` no longer reports many valid values. A value is now accepted when it matches the formal syntax that the CSS specifications define for the property. Examples are `position-try-fallbacks: flip-block flip-inline`, `position-area: start end`, `anchor-name: --a, --b`, `columns: 2 10rem`, `image-rendering: pixelated`, `box-shadow: none`, `transform-style: preserve-3d`, `grid-template-columns: subgrid`, `transition: opacity 1s allow-discrete`, `linear()` easing functions, gradients such as `linear-gradient(in oklch, red, blue)`, and `calc-size()`. The CSS-wide keyword `revert-rule` is accepted for every property, and values that contain `if()` or `inherit()` are not checked. Values that only a specification draft defines are accepted too, even when no browser supports them yet.

The rule now reports some invalid values that it accepted before: `anchor-name` and `anchor-scope` names without commas, such as `--a --b`, the undefined tactic `flip-end`, `position-area` pairs that mix coordinate systems, such as `left block-start`, and repeated keywords in `contain`.
