---
"stillwind": patch
"@stillwind/cli": patch
"@stillwind/vscode-extension": patch
---

The `preview` setting of a project in `stillwind.config.ts` now takes effect. Previously, configuration loading rejected every value with `Invalid key`. Use it to select the comments that CSS previews show after values in editors and in the output of the `inspect`, `utilities`, and `variants` commands.
