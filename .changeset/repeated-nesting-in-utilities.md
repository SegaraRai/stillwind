---
"stillwind": minor
---

`repeated-nesting-selector` also reports selectors in `@utility` definitions, such as `& + &` in `@utility item`. Each `style()` call generates its own class for `&`, so such a selector does not match elements with different `style()` calls. Write the class of the utility for the other element, as in `.item + &`.

The rule no longer reports selectors that use `&` several times for the same element, such as `[&&]:mt-1` and `[&:not(&:hover)]:mt-1`, or selectors that also name a class for the other element, such as `[:is(&,.item)+&]:mt-1`.
