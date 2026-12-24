---
"stillwind": minor
"@stillwind/cli": minor
---

Remove the `compose-space` value of `@stillwind-format`. The package stylesheet has not used it since 0.18.0. If your stylesheet contains `@stillwind-format transform compose-space;`, remove the line. Two utilities that each set `transform` then override each other, as in Tailwind CSS. To combine them, let each utility set its own custom property and read all of them in `transform`, or use the individual properties `translate`, `rotate`, and `scale`.
