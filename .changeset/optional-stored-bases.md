---
"stillwind": patch
---

`style()` accepts a base from a variable that can also hold `null`, `undefined`, or `false`, such as `const base = active ? card : null`. Before, the build failed with `SW12002`, and only a condition written directly in the call worked.

A base that is `null` or `undefined` at runtime although its type does not say so, for example in a project without `strictNullChecks`, adds no classes instead of throwing an error.
