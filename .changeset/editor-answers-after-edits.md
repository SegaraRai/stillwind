---
"stillwind": patch
"@stillwind/cli": patch
"@stillwind/vscode-extension": patch
---

Hover, completion, and colors answer much sooner after an edit in a large project. The language server now resolves the imports of all source files together when an editor request arrives before diagnostics. After an edit, it queries TypeScript again only for the edited file and the files that import it. A change to a closed source file, such as one that a formatter or another tool writes, no longer restarts the whole analysis. In a SvelteKit application where 256 source files are analyzed together, a completion after one typed character takes about 1 second instead of about 30 seconds.
