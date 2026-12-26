---
"stillwind": patch
"@stillwind/cli": patch
"@stillwind/vscode-extension": patch
---

Hover, completion, and diagnostics answer sooner after an edit of a stylesheet, and after a document closes. The language server keeps the TypeScript results of the source files, because a stylesheet does not change them. In a SvelteKit application where 256 source files are analyzed together, a hover after a stylesheet edit takes about 1.2 seconds instead of 3 seconds.
