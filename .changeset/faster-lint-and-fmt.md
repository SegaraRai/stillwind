---
"@stillwind/cli": patch
"@stillwind/analysis": patch
"@stillwind/language-server": patch
"@stillwind/integration": patch
---

`stillwind lint` and `stillwind fmt` finish sooner, especially in projects with many source files. The analysis reuses import resolutions, type-checker results, and editor previews between the files of one run, and renders previews only for requests that show them. Loading a CSS graph with `@plugin` statements or a Tailwind CSS configuration is also faster, which shortens builds, development server startup, and the first editor analysis. Diagnostics, fixes, and formatting output are unchanged.
