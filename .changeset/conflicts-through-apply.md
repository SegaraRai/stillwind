---
"stillwind": patch
"@stillwind/cli": patch
"@stillwind/vscode-extension": patch
---

`conflicting-utilities` compares the declarations that a `@utility` adds with `@apply` and `@variant`. For example, it reports `style("heading-row mb-2")` when `heading-row` contains `@apply mb-4`. Before, it compared only the declarations written directly in the definition. In stylesheets, the rule also compares the nested rules of the utilities in an `@apply` statement. Projects can see new findings.

`missing-view-transition-name` no longer reports a style whose `view-transition-name` comes from a utility that a `@utility` applies.
