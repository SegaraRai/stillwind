---
"@stillwind/host": minor
"@stillwind/analysis": minor
"@stillwind/vscode-extension": minor
---

Browser projects now take type facts from the TypeScript 7.1.2 checker, the same checker that Node projects use through tsrs, instead of from TypeScript 6. The checker runs in the experimental TypeScript WebAssembly reactor, so the web version of the VS Code extension downloads about 10 MB more when it first checks types. `BrowserTypeFactsService` queries now return promises. `BrowserProject` and `BrowserAnalysisWorkspace` accept a `typescript` option that loads the reactor. Without that option, browser type facts need the `@typescript/typescript-wasip1-wasm` and `typescript` packages, both at version 7.1.2. The standard library declarations no longer need to be in the virtual files.
