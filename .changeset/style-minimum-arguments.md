---
"stillwind": patch
---

The types of `style()` and `style.css()` now require at least one argument, as `style.media()` and `style.when()` already do. `style()` without arguments and `style.css()` without arguments are type errors, because they produce no CSS. `style.css()` still accepts the options object as its only argument, such as `style.css({ template: "card" })`, which returns only the CSS of the template. A `style()` call that spreads an array variable, such as `style(...inputs)`, is now also a type error. The compiler already ignored such a spread and reported it with `invalid-style-input`. Spread an array literal instead.
