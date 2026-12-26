---
"stillwind": patch
"@stillwind/cli": patch
"@stillwind/vscode-extension": patch
---

The language server ignores content changes of existing files that no analysis has read, such as a closed test file that another tool writes. Each change of such a file in the configured `files` restarted the analysis, which took about 3 seconds in a large SvelteKit application.
