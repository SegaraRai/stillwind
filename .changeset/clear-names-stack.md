---
"stillwind": minor
"@stillwind/cli": minor
---

A `@utility` with the exact name of a built-in utility now adds to it instead of replacing it, as in Tailwind CSS 4.3.5. `@utility text-sm { color: red; }` keeps the font size of `text-sm`. When both set the same property, `utilityOrder` decides which one wins:

- With the default `"authored"`, your definition wins, so `@utility p-4 { padding: 3px; }` still changes the padding of `p-4`. Other declarations of the built-in utility now also apply.
- With `"tailwind"`, the built-in declaration wins, as in Tailwind CSS.

To replace the built-in utility completely, remove its name before your definition:

```css
@stillwind-undef-utility text-sm;

@utility text-sm {
  font-size: 13px;
}
```

`@stillwind-undef-utility` with an exact name now also removes that name from definitions such as `p-*` and `shadow-*`, together with its modifiers, such as `shadow-lg/50`. The new `overridden-definition` lint rule warns about definitions that another definition of the same utility overrides.
