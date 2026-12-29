---
"@stillwind/cli": patch
"stillwind": patch
---

`stillwind lint`, `check`, `fmt`, and `inspect` no longer fail with `Incomplete analysis` only because a file imports JSON, a package without type declarations, or a module that TypeScript cannot resolve, such as an SVG file without a type declaration. They still report incomplete analysis when `style()` needs the type of a value from an unresolved import.
