---
"stillwind": patch
"@stillwind/integration": patch
---

Builds emit the theme values that plugins define on demand, such as Iconify icon images, in one order whichever modules ask for them first, so the same sources build the same CSS and asset hashes every time.
