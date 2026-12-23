---
"stillwind": minor
"@stillwind/cli": minor
---

Your stylesheet can now use more of the CSS features of Tailwind CSS 4.3.5:

- Conditions of `@media`, `@container`, `@custom-media`, and `@supports` accept `--theme()` and `theme()`, also in `@custom-variant`, arbitrary variants, plugins, and `--breakpoint-*` tokens. Before, one such condition stopped the whole stylesheet from compiling.
- `@custom-variant` accepts `@variant` in its block, so a variant can share a breakpoint such as `md`. It also accepts mixed lists such as `(&:hover, @media print)`, `@layer`, and a direct `@slot` beside nested rules. `group-*`, `peer-*`, `in-*`, and `has-*` accept variants such as `(.dark &)`.
- `@variant` wraps rules outside a style rule, such as `@variant dark { :root { ... } }`. Before, the block was left out without a report.
- `@utility` accepts `--default()`, `ratio`, and the `vector`, `generic-name`, `absolute-size`, and `relative-size` types. A candidate without a modifier now leaves out only the declarations that read `--modifier()`.
- `@theme` accepts the namespaces of single utilities, such as `--margin-*`, `--width-*`, `--background-color-*`, and `--border-width-*`, `--opacity-*` tokens as color modifiers, `--default-border-width` and similar defaults, `--text-*--letter-spacing` and `--font-*--font-feature-settings`, escaped names such as `--spacing-1\/2`, and `static inline`.
- `max-w-screen-*` utilities exist for each breakpoint, and `ease` and `animate` for `--ease` and `--animate`.
