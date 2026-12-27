---
"stillwind": patch
---

With `utilityOrder: "tailwind"`, a `@utility` that contains `@apply` has the same place in the generated CSS as in Tailwind CSS. Before, the applied utilities did not count, so `heading-row` overrode `mb-2` when `heading-row` contained `@apply mb-4 flex`, although `mb-2` wins in Tailwind CSS. The generated CSS of such projects can change.
