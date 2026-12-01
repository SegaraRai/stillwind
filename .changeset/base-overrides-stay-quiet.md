---
"stillwind": patch
---

`interfering-imported-style-base`, `ambiguous-style-base-order`, and `conflicting-provider-properties` no longer report a style that overrides a property of a style that it is built on. For example, `style(base, "p-4")` with an imported `base` that sets padding, and `style(base, "@container")` with a `base` that calls `asContainer()`, are no longer reported. Two bases are also no longer reported when one of them sets the property on top of a style that the other base is built on. These rules still report bases whose order the code does not decide.
