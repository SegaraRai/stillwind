---
"stillwind": patch
---

`prefer-typed-variables` no longer reports a custom property in a utility that accepts values of only one type, such as `bg-size-(--size)`, `mask-position-(--position)`, or `outline-offset-(--offset)`. Before, the rule also counted the types of a utility with a shorter name, such as `bg-*`, and its fix changed `bg-size-(--size)` to `bg-size-(bg-size:--size)`. When both rules are enabled, `prefer-canonical-utilities` now removes such an unnecessary type hint, so its fix changes `bg-size-(bg-size:--size)` back to `bg-size-(--size)`. The message for a rejected value such as `bg-size-[red]` also no longer suggests types that the utility does not accept, such as `color`.
