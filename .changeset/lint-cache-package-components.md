---
"stillwind": patch
"@stillwind/cli": patch
---

`stillwind lint` and `stillwind check` reuse stored results for files that import components from a package, such as `astro/components`. These files were analyzed again in each run. Runs without changes also read the stored results faster: about 1 second instead of 1.5 seconds in an application with 524 source files.
