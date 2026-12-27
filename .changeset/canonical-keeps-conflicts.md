---
"stillwind": patch
"@stillwind/cli": patch
"@stillwind/vscode-extension": patch
---

The fix of `prefer-canonical-utilities` no longer removes a utility that another one overrides with a different value. Before, `stillwind lint --fix` changed `mb-2 mb-4` to `mb-4`, which also removed the `conflicting-utilities` finding. Now both utilities stay, and `conflicting-utilities` reports them. Utilities that do not conflict are still combined, such as `w-4 h-4` into `size-4`.
