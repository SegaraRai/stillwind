---
"stillwind": patch
"@stillwind/cli": patch
---

`stillwind check` and `stillwind lint` run faster in workspaces whose source files import many files outside the configured `files`, such as the sources of other workspace packages. The commands now find these files before they query TypeScript, instead of updating the TypeScript program each time a query finds more of them. In a workspace with 7 such updates, resolving the imports took 1.4 seconds instead of 2.6 seconds.
