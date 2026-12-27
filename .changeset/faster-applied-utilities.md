---
"stillwind": patch
---

Compilation, lint, and class sorting are faster in projects whose `@utility` definitions use `@apply`. Since 0.20.0, each use of such a utility resolved the utilities that it applies again to find its order. They are now resolved once for each stylesheet version.
