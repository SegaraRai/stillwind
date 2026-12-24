# Tailwind CSS v4 coverage map

The source of truth for this suite is the `tailwindcss` version pinned by
`@stillwind-internal/tools-tailwind`. The fixture families mirror the upstream compiler's public
candidate and directive surface, rather than Stillwind's current implementation
details.

| Upstream surface                    | Fixture family                                       | Representative coverage                                                                                                                                               |
| ----------------------------------- | ---------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Theme, Preflight, CSS layers        | `foundations`                                        | default theme, reset, `@theme`, static variables                                                                                                                      |
| Accessibility and interaction       | `accessibility-interaction`                          | a11y, pointer, touch, scroll, form controls                                                                                                                           |
| Layout and sizing                   | `layout`, `layout-positioning`                       | flex/grid, spacing, display, box model, position, overflow                                                                                                            |
| Typography                          | `typography`                                         | font, text, lists, truncation, text decoration                                                                                                                        |
| Backgrounds, borders, effects       | `backgrounds-gradients`, `borders-effects`           | colors, gradients, masks, borders, rings, shadows                                                                                                                     |
| Color compatibility                 | `color-fallback`                                     | opacity boundaries, theme aliases, runtime colors and opacity, nested mixes, shadows, rings, gradients, and nested utility conditions                                 |
| Filters, transforms, motion         | `filters-transforms`, `transitions-animation`        | transforms, filters, transitions, animation                                                                                                                           |
| Responsive and container queries    | `responsive-container`                               | breakpoints, range queries, containers                                                                                                                                |
| Structural and relational variants  | `relational-variants`, `pseudo-elements`             | group, peer, `has`, `in`, structural pseudo classes, pseudo elements                                                                                                  |
| Media and preference variants       | `media-preference-variants`                          | dark, print, reduced motion, orientation, contrast                                                                                                                    |
| Dynamic variant grammar             | `variant-grammar`                                    | arbitrary, compound, group/peer modifiers, aria/data, nth, supports, responsive, container, composition                                                               |
| Variant generation order            | `variant-order`                                      | state, compound, responsive, container, conditional, and mixed variant ordering on one element                                                                        |
| Default variant surface             | `catalog/variants`                                   | the complete upstream `getVariants` IntelliSense metadata and parameter suggestions                                                                                   |
| Candidate grammar                   | `candidate-syntax`                                   | negative, important, arbitrary property/value, `supports`                                                                                                             |
| CSS directives and extension points | `custom-css`                                         | `@utility`, `@custom-variant`, custom properties                                                                                                                      |
| CSS directives and source syntax    | `directives`, `legacy-directives`, `resources`       | `@apply`, `@variant`, `@tailwind utilities`, selector/block `@custom-variant`, inline `@source`, brace expansion, source negation, `@reference`, `@config`, `@plugin` |
| Theme and value functions           | `theme-functions`                                    | `--theme()`, `theme()`, `--alpha()`, and `--spacing()` in declarations, conditions, tokens, and arbitrary values                                                      |
| Custom variant definitions          | `custom-variants`                                    | nested `@variant`, mixed lists, layers, several slots, ancestor selectors, and `@variant` outside style rules                                                         |
| Custom utility definitions          | `custom-utilities`                                   | optional modifiers, `--default()`, value types, and definitions with the name of a built-in utility                                                                   |
| Theme namespaces and options        | `theme-namespaces`, `theme-options`                  | namespaces of single utilities, token names, sub-properties, defaults, resets, keyframes, `inline`, `static`, and `reference`                                         |
| Authored CSS                        | `authored-css`                                       | `@property` fallbacks, CSS mixins, and `@apply` in `@page`                                                                                                            |
| Direct upstream registrations       | `builtins`, `catalog/direct-registrations`           | every direct `staticUtility`, `functionalUtility`, static, functional, and compound variant registration                                                              |
| Default theme class space           | `default-completions`, `catalog/default-completions` | every class in upstream's default `getClassList` IntelliSense snapshot                                                                                                |

Each row may contain several compact candidate sets. When adding a compiler
feature, put it in its semantic family (or add one family) and regenerate the
whole Markdown block with the pinned oracle. This keeps the suite small,
complete at the public-feature level, and mechanically reproducible.

The upstream test suites consulted when expanding this map are:

- `packages/tailwindcss/src/utilities.test.ts`
- `packages/tailwindcss/src/variants.test.ts`
- `packages/tailwindcss/src/candidate.test.ts`
- `packages/tailwindcss/src/index.test.ts`
- `packages/tailwindcss/src/css-functions.test.ts`
- `packages/tailwindcss/src/compat/legacy-utilities.test.ts`
