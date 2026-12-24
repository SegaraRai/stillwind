---
title: Tailwind CSS compatibility
description: Check which Tailwind CSS v4 features, plugins, and CSS packages work in Stillwind, and what Stillwind does differently by design.
slug: docs/guides/tailwind-compatibility
---

Stillwind supports the utilities, variants, theme, CSS directives, and plugins of
Tailwind CSS v4. To move a project, follow
[Migrating from Tailwind CSS](/docs/guides/migrating-from-tailwind). This page
lists what works, how Stillwind checks it, what Stillwind adds, and where it differs.

For the usage of Tailwind features, see the
[Tailwind CSS documentation](https://tailwindcss.com/docs). To check the CSS of a
utility or variant, use [Built-in utilities and variants](/docs/utilities-and-variants).

## What works

| Tailwind feature                                                                                                           | Support                                                              |
| -------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| Default theme and preflight                                                                                                | Included in `@import "stillwind"`                                    |
| Utilities and variants                                                                                                     | Supported, including arbitrary values, modifiers, and `!`            |
| [`@theme`](/docs/at-rules/theme), [`@utility`](/docs/at-rules/utility), [`@custom-variant`](/docs/at-rules/custom-variant) | Supported                                                            |
| [`@apply`](/docs/at-rules/apply), [`@variant`](/docs/at-rules/variant)                                                     | Supported                                                            |
| `--theme()`, `--spacing()`, `--alpha()`                                                                                    | Supported                                                            |
| `theme(--color-red-500)`                                                                                                   | Supported; v3 paths such as `theme(colors.red.500)` are not          |
| [`@plugin`](/docs/at-rules/plugin) with JavaScript plugins                                                                 | Supported; see [Plugins and CSS packages](#plugins-and-css-packages) |
| `@import` of CSS packages                                                                                                  | Supported; see [Plugins and CSS packages](#plugins-and-css-packages) |
| Tailwind configuration                                                                                                     | Set the `tailwind` field of the project in `stillwind.config.ts`     |

## How Stillwind checks compatibility

The test suite compares Stillwind with the Tailwind compiler. It runs both
compilers on the same input and fails when their results differ:

- For utilities and variants, it compares the generated CSS for each class in
  Tailwind's public class list and in its variant list.
- For plugins and CSS packages, it builds the same stylesheet with both compilers
  and compares the computed styles in Chrome.

The declarations inside a rule can stand in a different order from Tailwind's, as
[CSS ordering](/docs/concepts/css-ordering) describes. The computed styles stay the
same, except when you write [alternatives of one utility](#alternatives-of-one-utility)
together.

## Plugins and CSS packages

Tailwind CSS v4 plugins work in Stillwind in principle. The test suite runs the
following packages in Vite development and production builds and in Rspack
production builds. It also compares their output with Tailwind.

Load these packages with `@plugin`:

| Package                             | Example                                     |
| ----------------------------------- | ------------------------------------------- |
| `@tailwindcss/typography`           | `prose`, `prose-lg`, `prose-headings:`      |
| `@tailwindcss/forms`                | `form-input`, and the base styles of forms  |
| `daisyui`                           | `btn`, `card`, `badge`, themes              |
| `tailwindcss-animate`               | `animate-in`, `fade-in-50`                  |
| `tailwindcss-motion`                | `motion-preset-fade`, `motion-duration-700` |
| `tailwind-scrollbar`                | `scrollbar-thin`, `scrollbar-thumb-brand`   |
| `tailwindcss-radix`                 | `radix-state-open:`                         |
| `tailwindcss-react-aria-components` | `selected:`                                 |
| `@headlessui/tailwindcss`           | `ui-open:`                                  |
| `@iconify/tailwind4`                | `icon-[lucide--home]`                       |

For Iconify icons, Stillwind also provides the
[`@stillwind/plugin-iconify`](/docs/plugins/iconify) plugin.

Load these packages with `@import`:

| Package                      | Example                                |
| ---------------------------- | -------------------------------------- |
| `tw-animate-css`             | `animate-in`, `fade-in-50`             |
| `tailwindcss-animated`       | `animate-fade`, `animate-duration-700` |
| `tailwindcss-intersect`      | `intersect:`                           |
| `tailwindcss-safe-area`      | `pt-safe-or-4`                         |
| `tailwind-scrollbar-hide/v4` | `scrollbar-hide`                       |
| `preline/variants.css`       | `hs-dropdown-open:`                    |

Other plugins can use the same features. [`@plugin`](/docs/at-rules/plugin#tailwind-css-plugins)
lists the supported plugin API. JavaScript plugins need the `tailwindcss` package,
and CSS packages do not.

Some of these packages combine a base class with modifier classes, such as
`btn btn-outline` in daisyUI. The `conflicting-utilities` lint rule reports such
pairs by default. The [Plugins](/docs/lints/conflicting-utilities#plugins)
section of the rule page lists a setting for each package that stops these
reports.

The tests cover CSS. They do not run the JavaScript of a package, such as the
components of Preline. Plugins have no browser test with webpack or Next.js. Test
these combinations in your application.

### Class names that a plugin's selectors use

A plugin can select an element by a fixed class name. For example, the rules of
`prose` skip elements inside `not-prose`. [`style()`](/docs/guides/style) keeps
such a class in the `class` attribute, so `style("not-prose")` adds the class
`not-prose`. The class keeps its name only without variants, so
[invalid-marker-use](/docs/lints/invalid-marker-use) reports `hover:not-prose`.

## What Stillwind adds

These features have no equivalent in Tailwind CSS:

| Feature                                 | Page                                                                              |
| --------------------------------------- | --------------------------------------------------------------------------------- |
| `if()` variant and `--if()` function    | [Runtime conditions](/docs/guides/runtime-conditions)                             |
| `host:` variant                         | [Style the shadow host](/docs/guides/web-components#style-the-shadow-host)        |
| `or(...)` variant                       | [Match any of several variants](/docs/guides/style#match-any-of-several-variants) |
| Keyframes defined in a component        | [Animations](/docs/guides/animations)                                             |
| View transitions defined in a component | [View transitions](/docs/guides/view-transitions)                                 |
| Refs to other elements                  | [Element relationships](/docs/guides/element-relationships)                       |
| Logical properties for axis utilities   | [Logical axis utilities](/docs/concepts/stylesheets#logical-axis-utilities)       |
| Lint rules                              | [Checks in the editor and CI](/docs/guides/lint-adoption)                         |

## What Stillwind does not support

These differences come from the design of Stillwind. No setting changes them.

### Classes outside style()

Only `style()` calls generate utilities. Stillwind does not scan files, so these
features have no replacement:

- `@source`, `@source inline()`, and `source(...)` on `@import`
- A safelist of class names
- Tailwind classes inside a dependency
- Utility classes that JavaScript adds at runtime, such as `` `bg-${color}-600` ``

Write each utility that you need in a `style()` call in your own code. For HTML
that you do not control, see
[Avoid separate CSS](/docs/guides/recommended-practices#avoid-separate-css).

### The tw: class prefix

Stillwind generates unique class names, so utilities do not need a prefix. Write
`p-4` instead of `tw:p-4`. Theme variables can still collide with other CSS in the
page. To prefix them, set `themePrefix` on the project, as
[Migrating from Tailwind CSS](/docs/guides/migrating-from-tailwind#move-configuration)
describes. In a plugin, `prefix()` returns the class name unchanged.

### Nested utilities that style descendants

Some utilities style the descendants of an element, such as `prose` and its sizes.
When you nest two of them, both can set the same property of one inner element. In
Tailwind, the order of the utilities in the stylesheet decides which one wins. In
Stillwind, the order of the `style()` calls comes first:

```tsx
const page = style("prose lg:prose-xl");
const note = style("prose prose-sm");

<article {...page}>
  <aside {...note}>...</aside>
</article>;
```

On wide screens, Tailwind uses the sizes of `prose-xl` inside the note, because
`lg:` rules come last. Here Stillwind uses `prose-sm`, because `note` comes after
`page`. If the note is a component in another file that the page imports, its CSS
comes first, so `prose-xl` wins. [CSS ordering](/docs/concepts/css-ordering)
describes the order.

No lint rule reports this case, because the nesting is known only when the page
renders. To avoid it, place elements with different `prose` sizes next to each other
instead of inside each other. `not-prose` does not help, because it also excludes a
`prose` inside it.

### Alternatives of one utility

Two classes such as `blur-3xl` and `blur-none` set the same property to different
values, so only one of them takes effect. When you write both without a JavaScript
condition, Stillwind can choose a different one than Tailwind:

| Classes              | Tailwind    | Stillwind  |
| -------------------- | ----------- | ---------- |
| `blur-3xl blur-none` | `blur-none` | `blur-3xl` |
| `m-3.5 -m-1.5`       | `m-3.5`     | `-m-1.5`   |

The [conflicting-utilities](/docs/lints/conflicting-utilities) lint rule reports these
pairs. Keep only the class that you want. If you cannot change the classes yet, set
[`utilityOrder: "tailwind"`](/docs/configuration#generated-css) to choose the same
class as Tailwind in these examples.

A class under a JavaScript condition comes after the classes without one, so it wins,
and the lint rule does not report it:

```tsx
style("blur-3xl", clear && "blur-none");
style("md:blur-3xl", clear && "blur-none");
```

When `clear` is true, both calls remove the blur. In the second call, this also
applies to wide screens. In Tailwind, `md:blur-3xl` wins there, because `md:` rules
come after rules without a variant. `utilityOrder` does not change this order. To
keep the blur on wide screens, write `clear && "max-md:blur-none"`.

### Other differences

| Tailwind                                           | Stillwind                                                                                                            |
| -------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `@reference`                                       | Ignored; `@import` the stylesheet from the stylesheet of the project                                                 |
| `theme(--color-red-500)` in a declaration          | Becomes `var(--color-red-500)` instead of the value; conditions receive the value                                    |
| `@custom-variant x (@media print, screen)`         | One media query list, as in CSS; Tailwind reads `screen` as a selector                                               |
| `@utility p-4 { padding: 3px; }`                   | Overrides the built-in padding; `utilityOrder: "tailwind"` matches Tailwind, where the built-in one wins             |
| `--theme(--color-red-500 / 50)`                    | Mixes 50%; Tailwind writes 5000%, which browsers reject                                                              |
| `!important` on a `@theme` token                   | Stays in the declaration of the token                                                                                |
| `theme(colors.red.500)`                            | Stays in the CSS, where browsers reject it; use `--theme(--color-red-500)`                                           |
| `blocklist`                                        | Has no effect; use the `no-restricted-utilities` lint rule                                                           |
| Utilities that generate invalid CSS                | Rejected, such as `justify-baseline`, because `justify-content` has no such value                                    |
| `mask-t-from-[-25%]` and other negative mask stops | Accepted, because a gradient stop can have a negative position; Tailwind rejects them                                |
| `@import url("./local.css")`                       | Loaded like `@import "./local.css"`; Tailwind leaves it for the browser or bundler. Both keep imports of remote URLs |
| `before:group-hover:flex`, also with `peer-*`      | Styles `::before` while the group is hovered; in Tailwind it has no effect. `group-hover:before:flex` works in both  |
| `supports-[foo(x)]` with an unknown function       | Rejected, because the condition is never true                                                                        |
| `addVariant()` with the v3 `:merge()` form         | Skipped, as in Tailwind CSS v4                                                                                       |

[ignored-tailwind-feature](/docs/lints/ignored-tailwind-feature) reports the
features in your stylesheet that have no effect.
