---
"@stillwind/cli": patch
"@stillwind/analysis": patch
---

`stillwind check`, `stillwind lint`, and `stillwind fmt` no longer fail with `RangeError: Invalid string length` and `Stillwind analysis worker closed` on large projects. Each import that analysis follows now appears once in `graph.dependencies`.

In the results of `check()`, `lint()`, `format()`, and `inspect()` from `@stillwind/analysis/node`, `graph` no longer contains `modules`, `batches`, or `fixes`, and `graph.sources` contains only the sources that `graph.unverified` names. Read findings from `reports`.
