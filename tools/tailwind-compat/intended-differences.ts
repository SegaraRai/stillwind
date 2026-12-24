import type { UtilityOrder } from "./comparison.ts";

/** A fixture candidate for which Stillwind generates different CSS by design. */
interface IntendedDifference {
  /** Name of the fixture case. */
  name: string;
  /** Candidate of the case, or an empty string for a case that only has authored CSS. */
  candidate: string;
  /** The only `utilityOrder` mode with the difference. Absent when every mode has it. */
  utilityOrder?: UtilityOrder;
  /** Why Stillwind keeps the difference. */
  reason: string;
  /** Comparison text of the CSS that Stillwind must generate. */
  css: string;
}

/**
 * Differences from Tailwind that `guides/tailwind-compatibility.md` documents.
 *
 * The parity check fails when the output changes and when it becomes equal to
 * Tailwind's.
 */
export const intendedDifferences: IntendedDifference[] = [
  {
    name: "custom-variants.media-query-list",
    candidate: "outputs:flex",
    reason:
      "A comma inside `@media` separates media queries, as in CSS. Tailwind reads `screen` as a selector.",
    css: "@layer utilities{@media print,screen{.outputs\\:flex{display:flex}}}",
  },
  {
    name: "custom-utilities.builtin-names",
    candidate: "p-4",
    utilityOrder: "authored",
    reason:
      "The default order follows the stylesheet, so a definition after the package wins. Tailwind puts the functional utility last.",
    css: "@layer theme{:root,:host{--spacing:.25rem}}@layer utilities{.p-4{padding:calc(var(--spacing)*4);padding:3px}}",
  },
  {
    name: "functions.authored-theme-values",
    candidate: "legacy",
    reason:
      "`theme()` in a declaration refers to the token with `var()`, so the declaration follows a change of the token at runtime.",
    css: "@layer theme{:root,:host{--color-red-500:oklch(63.7%.237 25.331);--spacing:.25rem}}@layer utilities{.legacy{color:var(--color-red-500)}}.a{color:var(--color-red-500);margin:calc(var(--spacing)*2);fill:var(--color-red-500);background:#fb2c3680}@supports (color:color-mix(in lab,red,red)){.a{background:color-mix(in oklab,var(--color-red-500) 50%,transparent)}}",
  },
  {
    name: "theme-options.important-token",
    candidate: "bg-brand",
    reason: "A token keeps the priority that the stylesheet declares.",
    css: "@layer theme{:root,:host{--color-brand:red!important}}@layer utilities{.bg-brand{background-color:var(--color-brand)}}",
  },
  {
    name: "theme-namespaces.static-utility-tokens",
    candidate: "perspective-origin-top",
    reason:
      "Tailwind also reads the token as a value of `perspective-*` and writes a position to `perspective`, which is invalid CSS.",
    css: "@layer theme{:root,:host{--perspective-origin-top:10px 20px}}@layer utilities{.perspective-origin-top{perspective-origin:var(--perspective-origin-top)}}",
  },
  {
    name: "variants.supports-operator-spacing",
    candidate: "supports-[foo-not(display:grid)]:flex",
    reason: "`@supports` with an unknown function is never true, so the variant is rejected.",
    css: "",
  },
];
