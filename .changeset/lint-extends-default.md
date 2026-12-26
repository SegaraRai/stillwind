---
"stillwind": minor
"@stillwind/cli": minor
---

A `lint` setting without `extends` keeps the `recommended` preset and applies its `rules` after it. Before, such a setting turned off every rule that `rules` did not list, so `lint: { checkPlugins: true }` disabled the recommended checks. Projects whose `lint` setting has no `extends` can now see new findings, and errors among them fail `stillwind lint` and `stillwind check`. To use only your own rules as before, write `extends: []`. To turn off lint, write `lint: false`.
