---
title: Tailwind CSS compatibility
description: Check which Tailwind CSS v4 features, plugins, and CSS packages work in Stillwind, and what Stillwind does differently by design.
slug: docs/guides/tailwind-compatibility
---

Stillwind supports the utilities, variants, theme, CSS directives, and plugins of
Tailwind CSS v4. For every class in Tailwind's public class list, the test suite checks
that Stillwind generates equivalent CSS. The only exceptions are a few classes, such as
`justify-baseline`, for which Tailwind writes CSS that browsers reject.

When you move a project, check
[four points](#what-to-check-when-you-move-a-project) that follow from how `style()`
works. [Migrating from Tailwind CSS](/docs/guides/migrating-from-tailwind) describes the
steps.

For the usage of Tailwind features, see the
[Tailwind CSS documentation](https://tailwindcss.com/docs). To check the CSS of a
utility or variant, use [Built-in utilities and variants](/docs/utilities-and-variants).

## What works

| Tailwind feature                                                                                                           | Support                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| Default theme and preflight                                                                                                | Included in `@import "stillwind"`                                                            |
| Utilities and variants                                                                                                     | Supported in [`style()`](/docs/guides/style), including arbitrary values, modifiers, and `!` |
| [`@theme`](/docs/at-rules/theme), [`@utility`](/docs/at-rules/utility), [`@custom-variant`](/docs/at-rules/custom-variant) | Supported                                                                                    |
| [`@apply`](/docs/at-rules/apply), [`@variant`](/docs/at-rules/variant)                                                     | Supported                                                                                    |
| `--theme()`, `--spacing()`, `--alpha()`                                                                                    | Supported                                                                                    |
| `theme(--color-red-500)`                                                                                                   | Supported; v3 paths such as `theme(colors.red.500)` are not                                  |
| [`@plugin`](/docs/at-rules/plugin) with JavaScript plugins                                                                 | Supported; see [Plugins and CSS packages](#plugins-and-css-packages)                         |
| `@import` of CSS packages                                                                                                  | Supported; see [Plugins and CSS packages](#plugins-and-css-packages)                         |
| Tailwind configuration                                                                                                     | Set the `tailwind` field of the project in `stillwind.config.ts`                             |

## Plugins and CSS packages

Stillwind runs Tailwind CSS v4 plugins. The test suite runs the following packages
in Vite development and production builds and in Rspack production builds. It also
compares their output with Tailwind.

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
and CSS packages do not. As in Tailwind CSS v4, `addVariant()` skips the v3
`:merge()` form. `prefix()` returns the class name unchanged.

Some of these packages combine a base class with modifier classes, such as
`btn btn-outline` in daisyUI. The `conflicting-utilities` lint rule reports such
pairs by default. The [Plugins](/docs/lints/conflicting-utilities#plugins)
section of the rule page lists a setting for each package that stops these
reports.

The tests cover CSS. They do not run the JavaScript of a package, such as the
components of Preline. Plugins have no browser test with webpack or Next.js. Test
these combinations in your application.

## What to check when you move a project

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

### Class names in the HTML

Stillwind writes generated class names to the `class` attribute instead of the names of
the utilities. This changes the result of code that reads class names:

- `[&_.flex]:p-2` and `[&_svg:not([class*='size-'])]:size-4` do not see the utilities
  of the inner elements. The same applies to JavaScript, such as
  `document.querySelector(".flex")`.
  [utility-class-selector](/docs/lints/utility-class-selector) reports such variants.
- `[&+&]:mt-4` matches two adjacent elements only when they share a generated class. In
  Tailwind, it also matches when their other classes differ, such as
  `[&+&]:mt-4 p-1` and `[&+&]:mt-4 p-2`.
  [repeated-nesting-selector](/docs/lints/repeated-nesting-selector) reports it. Use
  `gap` on the parent instead.
- `& + &` in `@utility item` does not match elements with different `style()` calls. In
  Tailwind, both elements have the class `item`. The same rule reports the selector. Write
  `.item + &` instead.
- A name that is not a utility, such as `js-hook`, is left out, and
  [unknown-utility](/docs/lints/unknown-utility) reports it. To keep the name for a
  selector or a script, pass it in a `class` field, such as
  `style("p-4", { class: "js-hook" })`.

Class names that a plugin, `@utility`, or `@custom-variant` uses in a selector stay as
written, as `group` and `peer` do. For example, the rules of `prose` skip elements
inside `not-prose`, so `style("not-prose")` adds the class `not-prose`. The class keeps
its name only without variants, so
[invalid-marker-use](/docs/lints/invalid-marker-use) reports `hover:not-prose`.

### Backslashes in arbitrary values

Arbitrary values follow the same rules as in Tailwind. `_` becomes a space, and `\_`
becomes an underscore. An underscore also stays in `url()` and in the first argument of
`var()` and `theme()`, so `w-[var(--my_width)]` needs no backslash. Other escapes, such
as `\201C`, stay in the CSS.

A utility in `style()` is part of a JavaScript string, and JavaScript processes the
backslashes of a string first. Write two backslashes for each one in the value, also in
a template literal:

| In `className="..."` with Tailwind | In `style("...")`            | CSS value      |
| ---------------------------------- | ---------------------------- | -------------- |
| `[grid-area:main\_content]`        | `[grid-area:main\\_content]` | `main_content` |
| `before:content-['\201C']`         | `before:content-['\\201C']`  | `'\201C'`      |

With one backslash, `"\_"` is the same string as `"_"`, so the value gets a space. The
build does not fail, and a lint rule reports the value only when the property does not
accept it. Stillwind does not evaluate `String.raw`, so replace it with a string that has
two backslashes. In CSS, such as in `@apply`, write one backslash.

### Which class wins

When two classes set the same property, the class whose CSS comes last usually wins. In
Tailwind, the order of the utilities and variants in the stylesheet decides, so `md:`
rules come after rules without a variant. In Stillwind, the order of files, `style()`
calls, and JavaScript conditions comes first, and the order of the stylesheet applies
only inside one generated class.
[What affects CSS order](/docs/concepts/css-ordering#what-affects-css-order) lists all
steps, with examples.

#### Bases and conditions

Utilities that you add to a base come after all CSS of the base, and utilities under a
JavaScript condition come after those without one:

```tsx
const base = style("md:p-4");
const compact = style(base, "p-2");

const image = style("md:blur-3xl", clear && "blur-none");
```

On wide screens, `compact` has the padding of `p-2`, and `image` has no blur when
`clear` is true. In Tailwind, `md:p-4` and `md:blur-3xl` win there, also after
`tailwind-merge`. [`utilityOrder`](/docs/configuration#generated-css) does not change
this order. To keep the value of the base on wide screens, limit the new utility to
smaller screens: `max-md:p-2` or `max-md:blur-none`.

#### Nested utilities that style descendants

Some utilities style the descendants of an element, such as `prose` and its sizes. When
you nest two of them, both can set the same property of one inner element:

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
comes first, so `prose-xl` wins.
[Files that pass styles to components](/docs/concepts/css-ordering#files-that-pass-styles-to-components)
describes how imports order the CSS of files.

No lint rule reports this case, because the nesting is known only when the page
renders. To avoid it, place elements with different `prose` sizes next to each other
instead of inside each other. `not-prose` does not help, because it also excludes a
`prose` inside it.

#### Alternatives of one utility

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

In `style("blur-3xl", clear && "blur-none")`, the class under the JavaScript condition
comes last and wins, and the lint rule does not report the pair.

## Settings that move

These Tailwind features have another place or form in Stillwind:

| Tailwind                                                 | Stillwind                                                                                                        |
| -------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `@config`                                                | The `tailwind` field of the project                                                                              |
| `important` and other options on `@import "tailwindcss"` | The settings that [Move configuration](/docs/guides/migrating-from-tailwind#move-configuration) lists            |
| `prefix(tw)` and `tw:p-4`                                | `p-4`, because the generated class names are unique; to prefix theme variables, set `themePrefix` on the project |
| `@reference`                                             | `@import` the stylesheet from the stylesheet of the project                                                      |
| `blocklist` in the Tailwind configuration                | The [no-restricted-utilities](/docs/lints/no-restricted-utilities) lint rule                                     |
| v3 paths such as `theme(colors.red.500)`                 | `--theme(--color-red-500)`; the v3 path stays in the CSS, where browsers reject it                               |

[ignored-tailwind-feature](/docs/lints/ignored-tailwind-feature) reports the
features in your stylesheet that have no effect.

## Smaller differences

Most of the following inputs are mistakes or have an unclear meaning. Stillwind rejects
them, or handles them as they are written. Three forms of valid CSS also differ.

### Inputs that do not work in Tailwind

For these inputs, Tailwind writes CSS that is invalid or never applies, or stops the
build:

| Input                                                                | Stillwind                                                                                                                   | Write instead                                    |
| -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| `justify-baseline`, `mask-conic-from-10`                             | Rejects the class, because CSS has no such value                                                                            | A valid value, such as `mask-conic-from-10%`     |
| `in-[>img]:flex`, `[color:]:flex`                                    | Rejects the class, because the selector is not valid                                                                        | A valid selector, such as `in-[img]:flex`        |
| `supports-(--foo)`, and `supports-[foo(x)]` with an unknown function | Rejects the class, because the condition is never true                                                                      | A declaration, such as `supports-[display:grid]` |
| An unknown name in `@apply` or `@variant`                            | Adds nothing, and a lint rule reports it                                                                                    | The name of a utility or variant that exists     |
| `--theme(--color-red-500 / 50)`                                      | Mixes 50%; Tailwind writes 5000%                                                                                            | `--theme(--color-red-500 / 50%)`                 |
| `before:group-hover:flex`, also with `peer-*`                        | Styles `::before` while the group is hovered                                                                                | `group-hover:before:flex`                        |
| `[::selection]:text-red-500`                                         | Styles the selection in the whole document, and [document-scoped-selector](/docs/lints/document-scoped-selector) reports it | `selection:text-red-500`                         |

Stillwind reports each rejected class with a lint rule, but the build continues. Run
`stillwind check` to find these classes.

### Inputs with an unclear meaning

| Input                                                         | Stillwind                                                                                                             | Tailwind                                   |
| ------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- | ------------------------------------------ |
| `not-[&_p]:flex`, and `not-*` of a custom variant without `&` | Rejects the class, because the inner variant styles descendants; to test for descendants, write `not-has-[p]:flex`    | Tests the element itself                   |
| `[:root]:flex`                                                | Styles `:root` in the whole document, and [document-scoped-selector](/docs/lints/document-scoped-selector) reports it | Styles the element only when it is `:root` |
| `@custom-variant x (@media print, screen)`                    | Reads one media query list, as in CSS                                                                                 | Reads `screen` as a selector               |
| `!important` on a `@theme` token                              | Keeps the priority in the declaration of the token                                                                    | Removes the priority                       |

### Valid CSS with another result

| Input                                     | Stillwind                                                                        | Tailwind                                     |
| ----------------------------------------- | -------------------------------------------------------------------------------- | -------------------------------------------- |
| `@utility p-4 { padding: 3px; }`          | Overrides the built-in padding, unless you set `utilityOrder: "tailwind"`        | Keeps the built-in padding                   |
| `theme(--color-red-500)` in a declaration | Writes `var(--color-red-500)`; conditions receive the value                      | Writes the value                             |
| `@import url("./local.css")`              | Loads the file, as for `@import "./local.css"`; both keep imports of remote URLs | Leaves the import for the browser or bundler |

Stillwind also accepts negative mask stops, such as `mask-t-from-[-25%]`, which Tailwind
rejects.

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

## How Stillwind checks compatibility

The test suite compares Stillwind with the Tailwind compiler. It runs both
compilers on the same input and fails when their results differ in a way that this
page does not describe:

- For utilities and variants, it compares the generated CSS for each class in
  Tailwind's public class list and in its variant list.
- For plugins and CSS packages, it builds the same stylesheet with both compilers
  and compares the computed styles in Chrome.

The declarations inside a rule can stand in a different order from Tailwind's. This
changes the computed styles only for
[alternatives of one utility](#alternatives-of-one-utility).
