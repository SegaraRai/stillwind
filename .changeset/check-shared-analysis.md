---
"@stillwind/cli": patch
"@stillwind/analysis": patch
---

`stillwind check`, `stillwind lint`, and `stillwind fmt` now analyze all files of a project together, so a module that many files import is checked and compiled once instead of once for each importer. A 230-file SvelteKit project that took 29 seconds now takes about 9 seconds. The findings and the sorted output stay the same.
