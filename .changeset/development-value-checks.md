---
"stillwind": patch
---

Development builds now report runtime values that contradict their types, instead of dropping a class silently or failing with an unrelated error:

- A ref, keyframes, or view transition that is missing, or that is not one of the declarations its type names.
- A recipe option value that the recipe does not define, and recipe options that are not an object, such as `null`.
- A custom property value without CSS text, such as a plain object, which became `[object Object]`.

Production builds are unchanged.
