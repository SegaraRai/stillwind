# @stillwind/cli

## 0.21.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.21.0
  - @stillwind/language-server@0.21.0
  - @stillwind/native@0.21.0

## 0.20.2

### Patch Changes

- `stillwind lint`, `check`, `fmt`, and `inspect` no longer fail with `Incomplete analysis` only because a file imports JSON, a package without type declarations, or a module that TypeScript cannot resolve, such as an SVG file without a type declaration. They still report incomplete analysis when `style()` needs the type of a value from an unresolved import.

- Updated dependencies:
  - @stillwind/analysis@0.20.2
  - @stillwind/language-server@0.20.2
  - @stillwind/native@0.20.2

## 0.20.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.20.1
  - @stillwind/language-server@0.20.1
  - @stillwind/native@0.20.1

## 0.20.0

### Minor Changes

- `conflicting-utilities` names the utility that has no effect when the other one overrides everything that it sets, as in "`mb-2` has no effect, because `heading-row` overrides it". A note describes how to remove it or how to let it override the other utility. When both utilities have an effect, the message names only the overlapping properties, as before.

- A `lint` setting without `extends` keeps the `recommended` preset and applies its `rules` after it. Before, such a setting turned off every rule that `rules` did not list, so `lint: { checkPlugins: true }` disabled the recommended checks. Projects whose `lint` setting has no `extends` can now see new findings, and errors among them fail `stillwind lint` and `stillwind check`. To use only your own rules as before, write `extends: []`. To turn off lint, write `lint: false`.

### Patch Changes

- The fix of `prefer-canonical-utilities` no longer removes a utility that another one overrides with a different value. Before, `stillwind lint --fix` changed `mb-2 mb-4` to `mb-4`, which also removed the `conflicting-utilities` finding. Now both utilities stay, and `conflicting-utilities` reports them. Utilities that do not conflict are still combined, such as `w-4 h-4` into `size-4`.

- `conflicting-utilities` compares the declarations that a `@utility` adds with `@apply` and `@variant`. For example, it reports `style("heading-row mb-2")` when `heading-row` contains `@apply mb-4`. Before, it compared only the declarations written directly in the definition. In stylesheets, the rule also compares the nested rules of the utilities in an `@apply` statement. Projects can see new findings.

  `missing-view-transition-name` no longer reports a style whose `view-transition-name` comes from a utility that a `@utility` applies.

- The `preview` setting of a project in `stillwind.config.ts` now takes effect. Previously, configuration loading rejected every value with `Invalid key`. Use it to select the comments that CSS previews show after values in editors and in the output of the `inspect`, `utilities`, and `variants` commands.

- Updated dependencies:
  - @stillwind/analysis@0.20.0
  - @stillwind/language-server@0.20.0
  - @stillwind/native@0.20.0

## 0.19.1

### Patch Changes

- Linting and editor diagnostics are fast again for arbitrary colors with an opacity modifier in utilities that only set a color, such as `bg-[#f00]/50` and `fill-[#f00]/50`. Since 0.19.0, the search for a shorter utility compared the CSS of every theme color for each of these candidates. One search takes less than 1 ms instead of about 40 ms.

- Completion opens quickly after a space or a variant such as `hover:`. The list contains the variants and the first 500 utilities until you type part of a utility name, and then every matching utility. This also applies to `@apply`. With the full utility registry, the list opens in about 0.1 seconds instead of 6 to 7 seconds.

- Hover, completion, and colors answer much sooner after an edit in a large project. The language server now resolves the imports of all source files together when an editor request arrives before diagnostics. After an edit, it queries TypeScript again only for the edited file and the files that import it. A change to a closed source file, such as one that a formatter or another tool writes, no longer restarts the whole analysis. In a SvelteKit application where 256 source files are analyzed together, a completion after one typed character takes about 1 second instead of about 30 seconds.

- `stillwind lint` and `stillwind check` reuse stored results for files that import components from a package, such as `astro/components`. These files were analyzed again in each run. Runs without changes also read the stored results faster: about 1 second instead of 1.5 seconds in an application with 524 source files.

- Hover, completion, and diagnostics answer sooner after an edit of a stylesheet, and after a document closes. The language server keeps the TypeScript results of the source files, because a stylesheet does not change them. In a SvelteKit application where 256 source files are analyzed together, a hover after a stylesheet edit takes about 1.2 seconds instead of 3 seconds.

- The language server ignores content changes of existing files that no analysis has read, such as a closed test file that another tool writes. Each change of such a file in the configured `files` restarted the analysis, which took about 3 seconds in a large SvelteKit application.

- Updated dependencies:
  - @stillwind/analysis@0.19.1
  - @stillwind/language-server@0.19.1
  - @stillwind/native@0.19.1

## 0.19.0

### Minor Changes

- Remove the `compose-space` value of `@stillwind-format`. The package stylesheet has not used it since 0.18.0. If your stylesheet contains `@stillwind-format transform compose-space;`, remove the line. Two utilities that each set `transform` then override each other, as in Tailwind CSS. To combine them, let each utility set its own custom property and read all of them in `transform`, or use the individual properties `translate`, `rotate`, and `scale`.

### Patch Changes

- `stillwind check` and `stillwind lint` run faster in workspaces whose source files import many files outside the configured `files`, such as the sources of other workspace packages. The commands now find these files before they query TypeScript, instead of updating the TypeScript program each time a query finds more of them. In a workspace with 7 such updates, resolving the imports took 1.4 seconds instead of 2.6 seconds.

- A `@utility` with nested rules now matches the same class names as in Tailwind CSS 4.3.5. One matching `--value()` anywhere in the body is sufficient, and the other declarations that do not match are left out:

  - With `@utility box-* { width: --value(integer); &:hover { line-height: --modifier(integer); } }`, `box-3` sets the width. Before, it was an unknown utility. `box-3/4` also works when the outer declaration reads the modifier and the nested rule reads the value.
  - With `@utility box-* { color: red; @media print { width: --value(integer); } }`, `box-foo` no longer matches. Before, it set the color.

- Builds, development servers, and `stillwind check` are faster in projects with many connected modules:

  - A build defines the plugin utilities of all source files together, such as the icons of `@stillwind/plugin-iconify`. Before, it compiled all earlier modules again for each module that used a new icon. When a plugin rejects a utility, the build fails only if it compiles a module that uses the utility.
  - Compilations of modules with the same dependencies share the search through these dependencies.
  - Changes to the theme and new plugin utilities compile the affected modules in parallel.

  In a SvelteKit application with about 470 source files, the production build took 20 seconds instead of 142 seconds.

- The `incompatible-property-value` lint rule no longer reports arbitrary values with several shadows, such as `shadow-[0_1px_red,0_2px_blue]` and `inset-shadow-[0_1px_red,0_2px]/25`. The `shadow` type hint also accepts such a list, as in `shadow-[shadow:0_1px_red,0_2px_blue]`.

- Updated dependencies:
  - @stillwind/analysis@0.19.0
  - @stillwind/language-server@0.19.0
  - @stillwind/native@0.19.0

## 0.18.0

### Minor Changes

- Tailwind CSS v3 configurations and plugins work in more cases.

  - `theme.screens` accepts `{ min }`, `{ max }`, `{ raw }`, and lists, and `theme.aria`, `theme.data`, and `theme.supports` define their variants. Before, `aria-polite` tested `aria-polite="true"` instead of the configured condition.
  - When `theme.screens` replaces the default screens, variants such as `md` keep their media query.
  - A list in `theme.dropShadow` gives one `drop-shadow()` for each shadow instead of invalid CSS.
  - Rules in which a plugin repeats the class of its own utility apply under variants and for `matchUtilities()`. With `@tailwindcss/typography`, `lg:prose-xl` now also sets the margins of the first and last child.
  - Container sizes no longer work as variants without `@`. `xs:flex` and `3xs:flex` were container queries, and are now unknown variants, as in Tailwind CSS. Write `@xs:flex`, or define `--breakpoint-xs`.

- Your stylesheet can now use more of the CSS features of Tailwind CSS 4.3.5:

  - Conditions of `@media`, `@container`, `@custom-media`, and `@supports` accept `--theme()` and `theme()`, also in `@custom-variant`, arbitrary variants, plugins, and `--breakpoint-*` tokens. Before, one such condition stopped the whole stylesheet from compiling.
  - `@custom-variant` accepts `@variant` in its block, so a variant can share a breakpoint such as `md`. It also accepts mixed lists such as `(&:hover, @media print)`, `@layer`, and a direct `@slot` beside nested rules. `group-*`, `peer-*`, `in-*`, and `has-*` accept variants such as `(.dark &)`.
  - `@variant` wraps rules outside a style rule, such as `@variant dark { :root { ... } }`. Before, the block was left out without a report.
  - `@utility` accepts `--default()`, `ratio`, and the `vector`, `generic-name`, `absolute-size`, and `relative-size` types. A candidate without a modifier now leaves out only the declarations that read `--modifier()`.
  - `@theme` accepts the namespaces of single utilities, such as `--margin-*`, `--width-*`, `--background-color-*`, and `--border-width-*`, `--opacity-*` tokens as color modifiers, `--default-border-width` and similar defaults, `--text-*--letter-spacing` and `--font-*--font-feature-settings`, escaped names such as `--spacing-1\/2`, and `static inline`.
  - `max-w-screen-*` utilities exist for each breakpoint, and `ease` and `animate` for `--ease` and `--animate`.

- A `@utility` with the exact name of a built-in utility now adds to it instead of replacing it, as in Tailwind CSS 4.3.5. `@utility text-sm { color: red; }` keeps the font size of `text-sm`. When both set the same property, `utilityOrder` decides which one wins:

  - With the default `"authored"`, your definition wins, so `@utility p-4 { padding: 3px; }` still changes the padding of `p-4`. Other declarations of the built-in utility now also apply.
  - With `"tailwind"`, the built-in declaration wins, as in Tailwind CSS.

  To replace the built-in utility completely, remove its name before your definition:

  ```css
  @stillwind-undef-utility text-sm;

  @utility text-sm {
    font-size: 13px;
  }
  ```

  `@stillwind-undef-utility` with an exact name now also removes that name from definitions such as `p-*` and `shadow-*`, together with its modifiers, such as `shadow-lg/50`. The new `overridden-definition` lint rule warns about definitions that another definition of the same utility overrides.

- More class names and stylesheets give the same CSS as Tailwind CSS 4.3.5.

  New class names:

  - `filter`, `filter-[...]`, `backdrop-filter`, `backdrop-filter-none`, `backdrop-filter-[...]`, `transform-[...]`, `@container-size`, `@container-size/<name>`, `@container-normal/<name>`, `bg-left-top`, `object-left-top`, `decoration-slice`, and `decoration-clone`.
  - Arbitrary values in `rotate-x-*`, `rotate-y-*`, `rotate-z-*`, `scale-x-*`, `scale-y-*`, `-order-*`, `-bg-linear-*`, and `-hue-rotate-*`.
  - Decimal ratios such as `aspect-8.5/11`, arbitrary interpolation modifiers such as `bg-linear-45/[in_hsl]`, and `text-[13px]/none`.
  - More type hints, such as `bg-[length:120px_120px]`, `outline-[number:3]`, and `font-[generic-name:ui-serif]`.

  Changed CSS:

  - `skew-[...]`, `divide-x-[...]`, and `divide-y-[...]` combine with other transforms and with `divide-x-reverse`.
  - Each shadow of a `drop-shadow-*` list becomes its own `drop-shadow()`, and `drop-shadow/25` works.
  - Shadow colors with an opacity that contain a variable receive a fallback for older browsers.
  - A theme token takes the place of a built-in utility with the same name, such as `--radius-full` for `rounded-full`.
  - The declarations of a variant no longer depend on the variants after it. `before:hover:flex` sets `content` also without hover, and `before:if(--open):flex` creates an empty `::before` also when the condition does not hold. Write `if(--open):before:flex` to create it only under the condition.
  - `has-[&>img]` tests a child of a descendant, as `:has(*>img)`.
  - `@custom-variant` accepts declarations beside nested rules, and `@apply --one --two;` stays in the output.
  - `--spacing(0px)` gives `0px`, `--spacing(1px)` gives the spacing scale, and `[color:red]/half` uses `--opacity-half`.

  Class names that no longer match, because Tailwind rejects them too:

  - Modifiers without an effect, such as `h-full/foo`, `max-lg/foo:flex`, and `nth-3/foo:flex`.
  - Bare numbers in another spelling, such as `px-.75`, `px-2.50`, `px-0.375`, and `nth--3:flex`, and fractions of `grow-*` and `shrink-*`, such as `grow-1.5`. Write `px-[0.375rem]` or `grow-[1.5]` instead.
  - A `@utility name-*` that does not read `--value()`.

- Remote stylesheets, Tailwind plugins, and `@utility` types now work as in Tailwind CSS 4.3.5.

  Fixed:

  - `@import url("https://...")`, such as an import of Google Fonts, stays in the generated CSS. Before, it was removed with a warning.
  - `matchUtilities()` and `matchVariant()` of plugins in the `tailwind.plugins` field of the project define their utilities and variants.
  - In plugins and configurations, `theme("fontSize.base")` returns the size with its line height, `theme("fontSize.base[1].lineHeight")` works, and tokens with escaped names such as `--width-1\/2` replace the default values.
  - A plugin from `plugin.withOptions()` receives its default options when `@plugin` has none.
  - When a plugin registers `foo-bar` with `addUtilities()` and `foo-*` with `matchUtilities()`, `foo-bar` has the declarations of both.
  - `--theme(--x inline, fallback)` uses the fallback when the value of `--x` is `initial`.
  - A variant that uses `&` twice, such as `(&:checked + &)`, works inside `group-*`, `peer-*`, and `has-*`.
  - `@media theme(...)` and an unknown function in the conditions of an `@import` no longer stop the whole stylesheet from compiling.

  Changed:

  - A `@utility` accepts only the types that `--value()` lists. With `--value([integer])`, `name-[1px]` and `name-(--x)` no longer match. Write `name-(integer:--x)`, or add `[*]` to accept every value. `--value(--color-*)` accepts only tokens; add `[color]` for arbitrary colors.

### Patch Changes

- Fix more generated CSS that differed from Tailwind CSS 4.3.5:

  - A variant after a `@custom-variant` with a selector list applies to every selector of the list. With `(&:not(:hover), &:not(:active))`, `cant-hover:focus:underline` no longer underlines an element without focus.
  - `@apply my-utility!` also makes the declarations of the utilities that `my-utility` applies important.
  - `--color-\*: initial` resets a namespace, and `--value(--tab-size-\*)` and `--value([\*])` work, so formatters can escape the wildcard.
  - An `--animate-*` token keeps all `@keyframes` rules that its value names, also in a list of animations or after the duration.
  - `inset-shadow-[...]/25` keeps its inset shadow, and each shadow of an arbitrary list is inset.
  - Arbitrary shadows accept a variable as color, as in `shadow-[0_1px_var(--x)]`, and shadows without a color use `currentcolor`.
  - Arbitrary values with a variable inside a function set the property that the function fits. `text-[clamp(1rem,var(--x),3rem)]` sets the font size instead of the color.
  - `mask-[cover]` sets the mask size, `mask-[50%]` sets the mask position, `inset-ring-[2px]` sets the ring width, and `ring-offset-(--x)` sets the color. `mask-linear-[...]`, `mask-radial-[...]`, `mask-conic-[...]`, and `mask-radial-at-[...]` combine with the mask stop utilities.

- `space-x-reverse`, `space-y-reverse`, `divide-x-reverse`, and `divide-y-reverse` now work in the same string as the utility that they reverse, such as `style("space-x-4 space-x-reverse")`. Before, they had an effect only with `utilityOrder: "tailwind"` or under a JavaScript condition.

  The `conflicting-utilities` lint rule no longer reports these pairs, or a size and a color of `drop-shadow-*`, such as `drop-shadow-lg drop-shadow-red-500`. It also accepts your own utilities that only set a custom property that the other utility reads, as long as their CSS comes later.

- More combinations of class names give the same result as Tailwind CSS 4.3.5:

  - Two or more of `rotate-x-*`, `rotate-y-*`, `rotate-z-*`, and `skew-*` in one string no longer apply the transform several times.
  - A larger breakpoint overrides a smaller one that has another variant. For example, `lg:p-8` now wins over `md:motion-safe:p-4` on wide screens, and `md:opacity-75` wins over `sm:max-lg:opacity-50`.
  - `group-*` and `peer-*` after a variant with an ancestor or descendant selector, such as `[.dark_&]:group-hover:flex`, no longer depend on whether the group is inside or outside that ancestor.
  - `group-*` and `peer-*` after a pseudo-element of an element with an attribute condition, such as `data-open:after:group-hover:opacity-50`, now compile and match.
  - `in-[&>img]` tests a child of any element. Before, its CSS was not valid.
  - `-m-0`, `-top-0`, `-inset-0`, `-scroll-m-0`, `-indent-0`, and similar class names set `0px`. Before, their CSS was not valid.
  - `group-hover/[name]` and `peer-hover/[name]` are accepted and equal `group-hover/name` and `peer-hover/name`.

  `@stillwind-format transform compose-space` is no longer part of the package stylesheet. If your own utilities rely on it to join several `transform` values, add the line to your stylesheet.

- Fix generated CSS that differed from Tailwind CSS 4.3.5:

  - Two `@utility` definitions of one name no longer join into one broken declaration when a body does not end with a semicolon.
  - `--theme()` in `@utility` bodies, and `--alpha()` and `--spacing()` in `@theme` tokens, are replaced instead of written to the output.
  - `--theme(--color-red-500 / 0.5)` mixes 50% instead of 0.5%.
  - `@keyframes` in `@theme inline` and `@theme reference` blocks, and keyframes that only an arbitrary value such as `animate-[spin_1s]` uses, are emitted.
  - Tokens of `@theme reference` blocks have their value as the fallback of `var()`.
  - `inset-shadow-*`, `drop-shadow-*`, and `text-shadow-*` colors apply the opacity that a shadow size utility sets.
  - `color-mix()` colors in your own CSS and your own `@property` rules receive fallbacks for older browsers.
  - `--text-*: initial` keeps `text-shadow-*` utilities, and `--spacing: initial` keeps utilities such as `p-px`.
  - `--theme(--x, initial)` keeps its declaration, `@apply --mixin;` stays in the output, and `@apply` works in `@page` rules.
  - `@import` accepts the `theme()`, `prefix()`, and `source()` modifiers, which it ignores, instead of failing.

- Updated dependencies:
  - @stillwind/analysis@0.18.0
  - @stillwind/language-server@0.18.0
  - @stillwind/native@0.18.0

## 0.17.3

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.3
  - @stillwind/language-server@0.17.3
  - @stillwind/native@0.17.3

## 0.17.2

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.2
  - @stillwind/language-server@0.17.2
  - @stillwind/native@0.17.2

## 0.17.1

### Patch Changes

- Update `@webref/css` from 8.8.0 to 8.8.4. CSS validation now recognizes `display-visibility` and drops `background-tbd`. New values include `font-synthesis: oblique-only`, `word-break: keep-hangul`, and the `grid-lanes-*` values for `reading-flow`. You can specify an axis for `environment-rotate`. In `environment` and `environment-map`, `auto` and `none` must now appear alone.

- Updated dependencies:
  - @stillwind/analysis@0.17.1
  - @stillwind/language-server@0.17.1
  - @stillwind/native@0.17.1

## 0.17.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.0
  - @stillwind/language-server@0.17.0
  - @stillwind/native@0.17.0

## 0.16.0

### Minor Changes

- `stillwind check`, `stillwind lint`, and `stillwind fmt --check` now store the result of each file in `node_modules/.cache/stillwind` and reuse it in later runs while the file, the source files that it imports, the configuration, the stylesheets, and the TypeScript inputs stay the same. A repeated check of a 230-file SvelteKit project takes about 2 seconds instead of 9. Pass `--no-cache` to analyze every file. `--fix` and `fmt` without `--check` do not use stored results.

  `check()`, `lint()`, and `format()` from `@stillwind/analysis/node` accept `cache: true` for the same behavior. A reused result has no `graph.modules`, `graph.batches`, or `graph.fixes`, and its `graph.dependencies` contains only unresolved and unsupported dependencies.

### Patch Changes

- `stillwind check`, `stillwind lint`, and `stillwind fmt` no longer fail with `RangeError: Invalid string length` and `Stillwind analysis worker closed` on large projects. Each import that analysis follows now appears once in `graph.dependencies`.

  In the results of `check()`, `lint()`, `format()`, and `inspect()` from `@stillwind/analysis/node`, `graph` no longer contains `modules`, `batches`, or `fixes`, and `graph.sources` contains only the sources that `graph.unverified` names. Read findings from `reports`.

- `stillwind check`, `stillwind lint`, and `stillwind fmt` now analyze all files of a project together, so a module that many files import is checked and compiled once instead of once for each importer. A 230-file SvelteKit project that took 29 seconds now takes about 9 seconds. The findings and the sorted output stay the same.

- Analysis and builds now compile the modules of one batch on several threads when no custom name generator is configured, and compute the canonical spellings that `prefer-canonical-utilities` checks ahead of time. Compiling the 264 modules of a SvelteKit project took about 1.6 seconds and now takes about 0.7 seconds. The output stays the same.

- Utilities that share a name prefix but set different properties no longer mix in the default `"authored"` utility order. `stillwind fmt`, `prefer-sorted-utilities`, the editor, and the generated CSS now group them by property, so `text-base text-red-100 text-sm text-xs` becomes `text-base text-sm text-xs text-red-100`. The same applies to families such as `border-*`, `bg-*`, `font-*`, and `stroke-*`.

  Numbers in these names now sort by value, so `text-red-50` comes before `text-red-100`. When one `style()` call contains both, the utility that wins is now the same as in Tailwind CSS. Run `stillwind fmt` to update the order in your source files.

- Updated dependencies:
  - @stillwind/analysis@0.16.0
  - @stillwind/language-server@0.16.0
  - @stillwind/native@0.16.0

## 0.15.5

### Patch Changes

- `incompatible-property-value` no longer reports many valid values. A value is now accepted when it matches the formal syntax that the CSS specifications define for the property. Examples are `position-try-fallbacks: flip-block flip-inline`, `position-area: start end`, `anchor-name: --a, --b`, `columns: 2 10rem`, `image-rendering: pixelated`, `box-shadow: none`, `transform-style: preserve-3d`, `grid-template-columns: subgrid`, `transition: opacity 1s allow-discrete`, `linear()` easing functions, gradients such as `linear-gradient(in oklch, red, blue)`, and `calc-size()`. The CSS-wide keyword `revert-rule` is accepted for every property, and values that contain `if()` or `inherit()` are not checked. Values that only a specification draft defines are accepted too, even when no browser supports them yet.

  The rule now reports some invalid values that it accepted before: `anchor-name` and `anchor-scope` names without commas, such as `--a --b`, the undefined tactic `flip-end`, `position-area` pairs that mix coordinate systems, such as `left block-start`, and repeated keywords in `contain`.

- Updated dependencies:
  - @stillwind/analysis@0.15.5
  - @stillwind/language-server@0.15.5
  - @stillwind/native@0.15.5

## 0.15.4

### Patch Changes

- Type-aware analysis of Svelte and Astro components no longer slows down as a project grows. Before this change, Stillwind prepared the checker inputs of every component again each time it followed an import, and it resolved the Svelte declaration files again for each component. In one SvelteKit project with 157 files, `stillwind check` went from about 64 seconds to about 14 seconds.

- Updated dependencies:
  - @stillwind/analysis@0.15.4
  - @stillwind/language-server@0.15.4
  - @stillwind/native@0.15.4

## 0.15.3

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.3
  - @stillwind/language-server@0.15.3
  - @stillwind/native@0.15.3

## 0.15.2

### Patch Changes

- `incompatible-property-value` now accepts `anchor()` and `anchor-size()` in arbitrary values where CSS Anchor Positioning allows them, also inside math functions. For example, `w-[anchor-size(width)]`, `ms-[anchor-size(inline)]`, `top-[anchor(bottom)]`, and `max-h-[calc(anchor-size(height)_-_1rem)]` are no longer reported. `anchor()` is accepted in inset properties, and `anchor-size()` in sizing, inset, and margin properties. Other properties, such as `padding`, still report these functions, and so do calls with invalid arguments.

- `stillwind check`, `stillwind fmt`, and the language server analyze component files such as Svelte, Vue, and Astro files much faster. Before this change, the time to map source positions grew with the square of the file's projection size. In one SvelteKit project with 155 files, `stillwind check` went from about 80 seconds to about 13 seconds.

- `stillwind check` and `stillwind lint` report a value that cannot be analyzed only once, as an execution failure of the file that contains the value. Previously, every file that imported the component repeated the failure. The failure now shows the line and column of the value instead of a byte range. When the value has the general `StyleResult` type, such as a component prop that receives the styles of its caller, the message suggests typing the prop as `StyleProps` and passing `style.forward(prop)`.

- Updated dependencies:
  - @stillwind/analysis@0.15.2
  - @stillwind/language-server@0.15.2
  - @stillwind/native@0.15.2

## 0.15.1

### Patch Changes

- `stillwind lint` and `stillwind fmt` finish sooner, especially in projects with many source files. The analysis reuses import resolutions, type-checker results, and editor previews between the files of one run, and renders previews only for requests that show them. Loading a CSS graph with `@plugin` statements or a Tailwind CSS configuration is also faster, which shortens builds, development server startup, and the first editor analysis. Diagnostics, fixes, and formatting output are unchanged.

- Updated dependencies:
  - @stillwind/analysis@0.15.1
  - @stillwind/language-server@0.15.1
  - @stillwind/native@0.15.1

## 0.15.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.0
  - @stillwind/language-server@0.15.0
  - @stillwind/native@0.15.0

## 0.14.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.14.0
  - @stillwind/language-server@0.14.0
  - @stillwind/native@0.14.0

## 0.13.0

### Minor Changes

- CSS `@variant` rules now accept `or(...)` variant alternatives, such as `@variant md:or(hover,focus) { ... }`.

- `stillwind lint`, `fmt`, and `check` now analyze the projects of a configuration in parallel worker processes, so a configuration that lists several projects, such as a monorepo root, finishes sooner. Projects that share a target file are still analyzed together in one process. `lint`, `format`, and `check` in `@stillwind/analysis` accept a `concurrency` option that sets the maximum number of worker processes. By default, the maximum is half of the available parallelism.

### Patch Changes

- `prefer-canonical-utilities` no longer suggests a replacement that matches only for the current theme values. For example, it no longer suggests `rounded-md` for `rounded-[min(var(--radius-md),10px)]`, because the two differ when `--radius-md` is larger than `10px`.

  It also no longer uses the built-in value of `--radius` for a theme value that refers to `var(--radius)`, because the generated CSS does not declare that value. For example, with `--radius-lg: var(--radius)` in `@theme inline` and `--radius` declared in `:root`, it no longer suggests `rounded-lg` for `rounded-[4px]`.

- Hover previews now annotate conditional utilities and recipe variants/slots with rule-leading comments, show scoped previews when hovering recipe slots, variant axes, variant options, compound entries, and style sub-expressions, and filter `recipe({ ... })` call previews by static arguments and `defaultVariants`.

- Hover previews now annotate `color-mix()` and `light-dark()` color equivalents, evaluate `calc()` with `rem` dimensions when `themeValues` is disabled and inside `@media` / `@container` preludes, display registered `@property` definitions on `@stillwind-require-properties` arguments, preview `style.when()`, `style.ref()`, and `style.recipe()` calls and their variable references, and display the resolved JavaScript string literal for `style.media()` calls and references.

- Hover previews in the language server now omit redundant empty `& {}` rules inside selector variants, trim trailing blank lines from CSS code blocks, annotate active theme declarations hovered in stylesheets, omit redundant hexadecimal comments on shorthand hex theme tokens, omit marker-class notes under enclosing variants, and avoid treating unrelated `.at()` and `.in()` calls as ref variants.

- Analysis no longer prepares the TypeScript checker again each time CSS ordering reads a module that the analyzed files do not import for type information. `stillwind lint`, `fmt`, and `check` and the editor finish sooner in projects whose components are imported through other modules.

- Show marker documentation instead of a variant CSS block when hovering `style.ref()` declarations and ref marker references.

- Fix hover and completion previews for `if(...)`, `or(...)`, and `@scope` variants, and remove trailing spaces in `@starting-style` completion details.

- Variant hover and completion previews now mark where utility declarations or nested rules are inserted with `/* … */`.

- Updated dependencies:
  - @stillwind/analysis@0.13.0
  - @stillwind/language-server@0.13.0
  - @stillwind/native@0.13.0

## 0.12.0

### Minor Changes

- Added `stillwind check` and `stillwind check --fix` to run lint checks and utility sorting in a single analysis pass. `stillwind check` reports lint findings and files that need sorting without saving, and exits with `1` when errors or unsorted files remain. `stillwind check --fix` applies converged automatic fixes and utility sorting, saves changed files, and reports findings for the final sources. `@stillwind/analysis/node` exports the corresponding `check()` function, and `stillwind`'s agent instructions now recommend `stillwind check --fix`.

- Added `stillwind info` (and `info()` in `@stillwind/analysis/node`) to report each project's resolved root, stylesheet path, target and exclude globs, matched file count, registered plugins, sorting and `typeFacts` settings, and active lint rules in text or JSON format without compiling source files.

- Add `--limit <n>` to `stillwind check` and `stillwind lint` to cap displayed diagnostics while preserving full counts and exit codes, add `summary.byCode` and `summary.omittedDiagnostics` to `--format json`, and expose working-directory-relative `file` paths with 1-based `line` and `column` fields directly on JSON diagnostics and inspect previews.

- `stillwind utilities` and `stillwind variants` now accept `--names-only` to list matching names without formatting CSS previews. Pattern searches in `stillwind utilities` now also include placeholder patterns for functional utilities' non-enumerable domains, such as `p-<number>` and `p-[<length-percentage>]` (`kind: "pattern"` in JSON). `stillwind theme` now includes resolved values for tokens that reference other theme variables (`resolvedValue` in JSON, and inline comments in text output).

- Diagnostic actions in CLI output now distinguish automatic fixes from manual suggestions (`actions[].autofix`, `summary.autofixable`, and `(autofix)` / `(suggestion)` labels in text output), and the `--fix` hint is shown only when automatic fixes are available. `stillwind inspect` now explains why no previews were returned (`emptyReason`: `no-styles`, `line-out-of-range`, `column-out-of-range`, or `no-match-at-position`). Uncompiled runtime placeholder errors for every `style.*` macro now include guidance on build integration ordering and `docs/integrations.md`.

- Added project-scoped `hooks` (`defineHook` and `AnalysisHook` from `stillwind/config` and `@stillwind/config`) for in-memory formatting in `stillwind fmt` and `stillwind check`. Hooks support `setup`, `teardown`, and per-file `format` callbacks so formatters such as Oxfmt run after Stillwind utility sorting in one pass, including `--check`. `stillwind info` now also lists configured hook names.

### Patch Changes

- The `stillwind` package now bundles `docs/llms.txt`, a single-file index of all bundled Markdown documentation pages with relative paths and descriptions, and updates `AGENTS_TEMPLATE.md` and `skills/stillwind/SKILL.md` so coding agents can look up design-system tokens, utilities, and generated CSS without broken cross-skill links. The public `style()` overload now appears before the internal checker overload so TypeScript diagnostics report the public signature first. `stillwind inspect` now prints `docs:` lines for findings in text output, matching `stillwind lint`.

- Make editor integrations clearer. The VS Code extension shows a Stillwind status bar item that tells whether the project's `@stillwind/cli` or the bundled language server runs, and opens the output channel on click. A change to `stillwind.configFile` restarts the language server. **Stillwind: Sort Utilities** reports in the status bar when the utilities are already sorted. Stillwind at-rules in CSS files show descriptions and syntax on hover and in completion, and the Command Palette no longer lists internal commands. Diagnostics use `stillwind` as their source, and add the project path only when several projects report on the same file. Color utilities complete with color swatches, completion lists report when the catalog has more entries than they show, resolved completions keep their detail, Quick Fixes link to their diagnostics and mark the primary fix as preferred, and hovers name the project only when several projects give different results. The Prettier `stillwindConfig` option describes every `stillwind.config.*` format.

- Make CLI and build output easier to read. `stillwind --help` now highlights headings and options, lists `--format files` only for `stillwind fmt`, and suggests valid commands and `--help` for an unknown command or option. Text output colors file paths, codes, `note:`, `help:`, and `docs:` labels, shows `[project N]` only when results come from several projects, and gives `stillwind inspect` diagnostics the same colors and docs links. Compiler and lint messages no longer show internal byte offsets or debug values, name the conflicting framework and source format for `SW02001`, show the rejected prefix for `SW01001`, and use consistent punctuation and backticks. Unterminated blocks, nesting overflows, and syntax errors in CSS now point at the failing character instead of the whole stylesheet. When the failing CSS has no document URI, such as CSS that a plugin generates, the error message names that source and the byte offset. Vite reports compile errors in the error overlay with a clickable location and a code frame, and build warnings use the `stillwind: <rule>: <message> (<path>:<line>:<column>)` form.

- Updated dependencies:
  - @stillwind/analysis@0.12.0
  - @stillwind/language-server@0.12.0
  - @stillwind/native@0.12.0

## 0.11.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.11.0
  - @stillwind/language-server@0.11.0
  - @stillwind/native@0.11.0

## 0.10.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.10.1
  - @stillwind/language-server@0.10.1
  - @stillwind/native@0.10.1

## 0.10.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.10.0
  - @stillwind/language-server@0.10.0
  - @stillwind/native@0.10.0

## 0.9.0

### Patch Changes

- Each published npm package and the VS Code extension now include `CHANGELOG.md`, so you can read the release notes of the installed version in `node_modules` or on the extension page.

- Updated dependencies:
  - @stillwind/analysis@0.9.0
  - @stillwind/language-server@0.9.0
  - @stillwind/native@0.9.0

## 0.8.0

### Minor Changes

- `stillwind lint` prints a `docs:` line with the page that explains each finding, and the GitHub output includes it in the annotation. The language server links the code of each diagnostic to its page on the website.

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.8.0
  - @stillwind/language-server@0.8.0
  - @stillwind/native@0.8.0

## 0.7.0

### Patch Changes

- The npm package page now shows that each package includes TypeScript declarations. Packages without a root JavaScript entry declare an empty root module, so TypeScript setups that ignore `exports` report a missing export instead of resolving unrelated types.

- Updated dependencies:
  - @stillwind/analysis@0.7.0
  - @stillwind/language-server@0.7.0
  - @stillwind/native@0.7.0

## 0.6.0

### Patch Changes

- The packages now have npm keywords, so the npm search, the Astro integrations library, and other directories that read `keywords` can find them by the frameworks, build tools, and editors that they support. Each package description now states what the package does and which tools it supports.

- Updated dependencies:
  - @stillwind/analysis@0.6.0
  - @stillwind/language-server@0.6.0
  - @stillwind/native@0.6.0

## 0.5.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.5.0
  - @stillwind/language-server@0.5.0
  - @stillwind/native@0.5.0

## 0.4.1

### Patch Changes

- This release publishes the changes listed for 0.4.0. Version 0.4.0 was not published to npm or the VS Code extension marketplaces.

- Updated dependencies:
  - @stillwind/analysis@0.4.1
  - @stillwind/language-server@0.4.1
  - @stillwind/native@0.4.1

## 0.4.0

### Minor Changes

- Findings in `--format json` output now name the documentation page of their code in `docs`. The field uses the page in the installed `stillwind` package, or the website when the package has no such page.

- `stillwind utilities` and `stillwind variants` now show the canonical spelling of an exact name. Pass a CSS declaration as an arbitrary property, such as `[padding:16px]`, to find its utility without changing a file.

- `stillwind inspect` shows the CSS that source code generates. Select files, lines, or positions with paths and globs, and add `--format json` to read the result from scripts and coding agents.

- `stillwind theme`, `stillwind utilities`, and `stillwind variants` show the tokens, utilities, and variants of a project without an editor. Check exact names, search with `*` patterns, and receive the closest spelling for an unknown name.

- Editors that support pull diagnostics, including VS Code, now show Stillwind diagnostics for the files in open tabs. A file that is not open no longer shows diagnostics from a file that imports it. Other editors keep receiving published diagnostics.

### Patch Changes

- On Windows, VS Code no longer opens console windows for the TypeScript checker.

- On Windows, hover previews and other editor features now work in a file that another open file imports.

- On Windows, diagnostics in a file that another open file imports no longer disappear when you open that file, and their quick fixes now apply.

- Declaration files such as `vite-env.d.ts` that match a `*.ts` glob in `files` no longer make `stillwind lint` fail or show an analysis error in the editor.

- Changes to files that analysis never read no longer interrupt it. Other changes to closed files refresh analysis without restarting it, so editor features stay available during builds.

- Updated dependencies:
  - @stillwind/analysis@0.4.0
  - @stillwind/language-server@0.4.0
  - @stillwind/native@0.4.0

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.3.0
  - @stillwind/language-server@0.3.0
  - @stillwind/native@0.3.0

## 0.2.0

### Minor Changes

- The editor now finds the nearest `stillwind.config.*` from each opened file, so a monorepo works without a configuration file at its root.

### Patch Changes

- The Linux native bindings now load on glibc 2.17 and later. They previously failed to load on systems older than glibc 2.35, such as Debian 11 and Red Hat Enterprise Linux 9.

- The editor now shows a configuration error on the configuration file instead of on every open document.

- Updated dependencies:
  - @stillwind/analysis@0.2.0
  - @stillwind/language-server@0.2.0
  - @stillwind/native@0.2.0

## 0.1.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.1.0
  - @stillwind/language-server@0.1.0
  - @stillwind/native@0.1.0
