# stillwind

## 0.21.0

### Minor Changes

- `repeated-nesting-selector` also reports selectors in `@utility` definitions, such as `& + &` in `@utility item`. Each `style()` call generates its own class for `&`, so such a selector does not match elements with different `style()` calls. Write the class of the utility for the other element, as in `.item + &`.

  The rule no longer reports selectors that use `&` several times for the same element, such as `[&&]:mt-1` and `[&:not(&:hover)]:mt-1`, or selectors that also name a class for the other element, such as `[:is(&,.item)+&]:mt-1`.

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.21.0
  - @stillwind/native@0.21.0
  - @stillwind/projection@0.21.0

## 0.20.2

### Patch Changes

- Development builds now report runtime values that contradict their types, instead of dropping a class silently or failing with an unrelated error:

  - A ref, keyframes, or view transition that is missing, or that is not one of the declarations its type names.
  - A recipe option value that the recipe does not define, and recipe options that are not an object, such as `null`.
  - A custom property value without CSS text, such as a plain object, which became `[object Object]`.

  Production builds are unchanged.

- `stillwind lint`, `check`, `fmt`, and `inspect` no longer fail with `Incomplete analysis` only because a file imports JSON, a package without type declarations, or a module that TypeScript cannot resolve, such as an SVG file without a type declaration. They still report incomplete analysis when `style()` needs the type of a value from an unresolved import.

- `style()` accepts a base from a variable that can also hold `null`, `undefined`, or `false`, such as `const base = active ? card : null`. Before, the build failed with `SW12002`, and only a condition written directly in the call worked.

  A base that is `null` or `undefined` at runtime although its type does not say so, for example in a project without `strictNullChecks`, adds no classes instead of throwing an error.

- Updated dependencies:
  - @stillwind/config@0.20.2
  - @stillwind/native@0.20.2
  - @stillwind/projection@0.20.2

## 0.20.1

### Patch Changes

- Compilation, lint, and class sorting are faster in projects whose `@utility` definitions use `@apply`. Since 0.20.0, each use of such a utility resolved the utilities that it applies again to find its order. They are now resolved once for each stylesheet version.

- Class sorting is faster when many classes share variants, such as `md:hover:p-4` and `md:hover:flex`. `prefer-canonical-utilities` checks named utilities such as `p-4` faster.

- `space-x-*` and `space-y-*` with a custom property, such as `space-x-(--gap)` or `space-y-[var(--gap)]`, now add the margin on one side of each child, and `space-x-reverse` and `space-y-reverse` move it to the other side, as in Tailwind CSS. Before, both sides received the margin, and the reverse utilities had no effect.

- `prefer-typed-variables` no longer reports a custom property in a utility that accepts values of only one type, such as `bg-size-(--size)`, `mask-position-(--position)`, or `outline-offset-(--offset)`. Before, the rule also counted the types of a utility with a shorter name, such as `bg-*`, and its fix changed `bg-size-(--size)` to `bg-size-(bg-size:--size)`. When both rules are enabled, `prefer-canonical-utilities` now removes such an unnecessary type hint, so its fix changes `bg-size-(bg-size:--size)` back to `bg-size-(--size)`. The message for a rejected value such as `bg-size-[red]` also no longer suggests types that the utility does not accept, such as `color`.

- `prefer-typed-variables` reports a custom property only when a type hint can change the CSS of the utility. It no longer reports utilities such as `col-start-(--start)`, `row-end-(--end)`, `columns-(--columns)`, or `tab-(--size)`, whose type hints all give the same CSS. Before, its fix changed `col-start-(--start)` to `col-start-(integer:--start)`, although the property can also hold a value such as `span 2`.

  Messages about arbitrary values that contain nested brackets, such as `bg-[foo-[b]]`, now point at the complete value.

- Updated dependencies:
  - @stillwind/config@0.20.1
  - @stillwind/native@0.20.1
  - @stillwind/projection@0.20.1

## 0.20.0

### Minor Changes

- `conflicting-utilities` names the utility that has no effect when the other one overrides everything that it sets, as in "`mb-2` has no effect, because `heading-row` overrides it". A note describes how to remove it or how to let it override the other utility. When both utilities have an effect, the message names only the overlapping properties, as before.

- A `lint` setting without `extends` keeps the `recommended` preset and applies its `rules` after it. Before, such a setting turned off every rule that `rules` did not list, so `lint: { checkPlugins: true }` disabled the recommended checks. Projects whose `lint` setting has no `extends` can now see new findings, and errors among them fail `stillwind lint` and `stillwind check`. To use only your own rules as before, write `extends: []`. To turn off lint, write `lint: false`.

- Custom properties in `style()` and `style.recipe()` accept `null` and `undefined`, which do not set the property. You can pass an optional value directly, as in `style("w-(--size)", { "--size": size })`. When a later input omits a property, the value of an earlier input stays. An omitted property can inherit a value from an ancestor, so pass `false` to use the fallback of `var()` in any case.

  In development, a custom property with the value `NaN` now throws an error, because it usually comes from a failed calculation.

### Patch Changes

- The fix of `prefer-canonical-utilities` no longer removes a utility that another one overrides with a different value. Before, `stillwind lint --fix` changed `mb-2 mb-4` to `mb-4`, which also removed the `conflicting-utilities` finding. Now both utilities stay, and `conflicting-utilities` reports them. Utilities that do not conflict are still combined, such as `w-4 h-4` into `size-4`.

- `conflicting-utilities` compares the declarations that a `@utility` adds with `@apply` and `@variant`. For example, it reports `style("heading-row mb-2")` when `heading-row` contains `@apply mb-4`. Before, it compared only the declarations written directly in the definition. In stylesheets, the rule also compares the nested rules of the utilities in an `@apply` statement. Projects can see new findings.

  `missing-view-transition-name` no longer reports a style whose `view-transition-name` comes from a utility that a `@utility` applies.

- `style.forward()` accepts `false` and `undefined` for `style`. Vue components can forward their props without a type error or a development error when `style` is `false`. In projects that enable the TypeScript option `exactOptionalPropertyTypes`, you can pass optional props directly, as in `style.forward({ className, style })`.

- `!` on a `@utility` now also applies to the utilities that its body adds with `@apply`, as in Tailwind CSS. For example, `heading-row!` makes the margin of `@apply mb-4` in `heading-row` `!important`. Before, only the declarations written directly in the definition received `!important`. The `important: true` setting of a Tailwind configuration has the same effect on generated classes. These declarations can now override styles that they did not override before.

  `no-important` also reports `!` on a utility whose definition contains only `@apply`.

- The `preview` setting of a project in `stillwind.config.ts` now takes effect. Previously, configuration loading rejected every value with `Invalid key`. Use it to select the comments that CSS previews show after values in editors and in the output of the `inspect`, `utilities`, and `variants` commands.

- With `utilityOrder: "tailwind"`, a `@utility` that contains `@apply` has the same place in the generated CSS as in Tailwind CSS. Before, the applied utilities did not count, so `heading-row` overrode `mb-2` when `heading-row` contained `@apply mb-4 flex`, although `mb-2` wins in Tailwind CSS. The generated CSS of such projects can change.

- Projects that enable the TypeScript option `exactOptionalPropertyTypes` can pass `undefined` for optional settings in `stillwind.config.ts` and in the options of the build integrations and `@stillwind/plugin-iconify`, as in `important: production ? "#app" : undefined`. An `undefined` setting has the same effect as an omitted one. In these projects, webpack and Rspack configurations also accept `StillwindPlugin` without a type error.

  The functions in `naming` can return `undefined` to keep the default name without a type error. `withStillwind` from `@stillwind/integration/next` and `stillwindRules` from `@stillwind/integration/turbopack` omit `undefined` settings from the loader options, because Next.js rejects options that contain them.

- Updated dependencies:
  - @stillwind/config@0.20.0
  - @stillwind/native@0.20.0
  - @stillwind/projection@0.20.0

## 0.19.1

### Patch Changes

- Linting and editor diagnostics are fast again for arbitrary colors with an opacity modifier in utilities that only set a color, such as `bg-[#f00]/50` and `fill-[#f00]/50`. Since 0.19.0, the search for a shorter utility compared the CSS of every theme color for each of these candidates. One search takes less than 1 ms instead of about 40 ms.

- Completion opens quickly after a space or a variant such as `hover:`. The list contains the variants and the first 500 utilities until you type part of a utility name, and then every matching utility. This also applies to `@apply`. With the full utility registry, the list opens in about 0.1 seconds instead of 6 to 7 seconds.

- Hover, completion, and colors answer much sooner after an edit in a large project. The language server now resolves the imports of all source files together when an editor request arrives before diagnostics. After an edit, it queries TypeScript again only for the edited file and the files that import it. A change to a closed source file, such as one that a formatter or another tool writes, no longer restarts the whole analysis. In a SvelteKit application where 256 source files are analyzed together, a completion after one typed character takes about 1 second instead of about 30 seconds.

- `stillwind lint` and `stillwind check` reuse stored results for files that import components from a package, such as `astro/components`. These files were analyzed again in each run. Runs without changes also read the stored results faster: about 1 second instead of 1.5 seconds in an application with 524 source files.

- Hover, completion, and diagnostics answer sooner after an edit of a stylesheet, and after a document closes. The language server keeps the TypeScript results of the source files, because a stylesheet does not change them. In a SvelteKit application where 256 source files are analyzed together, a hover after a stylesheet edit takes about 1.2 seconds instead of 3 seconds.

- The language server ignores content changes of existing files that no analysis has read, such as a closed test file that another tool writes. Each change of such a file in the configured `files` restarted the analysis, which took about 3 seconds in a large SvelteKit application.

- Updated dependencies:
  - @stillwind/config@0.19.1
  - @stillwind/native@0.19.1
  - @stillwind/projection@0.19.1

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
  - @stillwind/config@0.19.0
  - @stillwind/native@0.19.0
  - @stillwind/projection@0.19.0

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
  - @stillwind/config@0.18.0
  - @stillwind/native@0.18.0
  - @stillwind/projection@0.18.0

## 0.17.3

### Patch Changes

- Vite builds of the same sources write the same revision to `stillwind-manifest.json` every time. With `emission: "split"`, the client chunks that load CSS contain this revision, so their content and file names also stay the same.

- Updated dependencies:
  - @stillwind/config@0.17.3
  - @stillwind/native@0.17.3
  - @stillwind/projection@0.17.3

## 0.17.2

### Patch Changes

- Builds emit the theme values that plugins define on demand, such as Iconify icon images, in one order whichever modules ask for them first, so the same sources build the same CSS and asset hashes every time.

- Updated dependencies:
  - @stillwind/config@0.17.2
  - @stillwind/native@0.17.2
  - @stillwind/projection@0.17.2

## 0.17.1

### Patch Changes

- Update `@webref/css` from 8.8.0 to 8.8.4. CSS validation now recognizes `display-visibility` and drops `background-tbd`. New values include `font-synthesis: oblique-only`, `word-break: keep-hangul`, and the `grid-lanes-*` values for `reading-flow`. You can specify an axis for `environment-rotate`. In `environment` and `environment-map`, `auto` and `none` must now appear alone.

- Updated dependencies:
  - @stillwind/config@0.17.1
  - @stillwind/native@0.17.1
  - @stillwind/projection@0.17.1

## 0.17.0

### Minor Changes

- Development builds now record where each `style()` call is written, as `path:line:column`, so you can find the call from browser developer tools. Each rule that the call generates declares the location first in the `--sw-source` custom property, which the stylesheet registers with `inherits: false`, and the props that the call returns carry it in the `data-stillwind-source` attribute. Rename either one with the `sourceLocations.property` and `sourceLocations.attribute` configuration fields, set a field to `false` to remove it, or set `sourceLocations: false` to remove both. Production builds record no location.

- Svelte components are now converted with the TypeScript 7 entry of `svelte2tsx`, so Svelte applications need `svelte2tsx` 0.7.64 or later instead of 0.7.56 or later. Applications do not need TypeScript 7: the converter uses the TypeScript 7 port that Stillwind installs.

- Vue components are now converted with `@vue/content-mapper` 4.0.0-alpha.13, the TypeScript 7.1 content mapper of Vue, instead of `@vue/language-core` 3. Replace `@vue/language-core` with `@vue/content-mapper@4.0.0-alpha.13` in Vue applications; Stillwind requires that exact version. Applications do not need TypeScript 7: the converter uses the TypeScript 7 port that Stillwind installs.

### Patch Changes

- Editor completion, hover, sorting, and lint fixes now parse each source with its own dialect instead of as TSX, so angle-bracket type assertions such as `<Card>value` in TypeScript files no longer disturb them. When a source has a syntax error that the parser cannot recover from, such as an unclosed string, these features use only the code up to the end of the line that contains the error.

- Type facts now come from tsrs 7.1.0, which follows the TypeScript 7.1.2 checker, instead of tsrs 7.1.0-beta.tsrs6, which followed the TypeScript 7.1 beta. Type facts for TypeScript and for Vue, Svelte, and Astro components follow the checker fixes of the TypeScript 7.1 release.

- Updated dependencies:
  - @stillwind/config@0.17.0
  - @stillwind/native@0.17.0
  - @stillwind/projection@0.17.0

## 0.16.0

### Patch Changes

- Analysis and builds now compile the modules of one batch on several threads when no custom name generator is configured, and compute the canonical spellings that `prefer-canonical-utilities` checks ahead of time. Compiling the 264 modules of a SvelteKit project took about 1.6 seconds and now takes about 0.7 seconds. The output stays the same.

- Utilities that share a name prefix but set different properties no longer mix in the default `"authored"` utility order. `stillwind fmt`, `prefer-sorted-utilities`, the editor, and the generated CSS now group them by property, so `text-base text-red-100 text-sm text-xs` becomes `text-base text-sm text-xs text-red-100`. The same applies to families such as `border-*`, `bg-*`, `font-*`, and `stroke-*`.

  Numbers in these names now sort by value, so `text-red-50` comes before `text-red-100`. When one `style()` call contains both, the utility that wins is now the same as in Tailwind CSS. Run `stillwind fmt` to update the order in your source files.

- Updated dependencies:
  - @stillwind/config@0.16.0
  - @stillwind/native@0.16.0
  - @stillwind/projection@0.16.0

## 0.15.5

### Patch Changes

- `incompatible-property-value` no longer reports many valid values. A value is now accepted when it matches the formal syntax that the CSS specifications define for the property. Examples are `position-try-fallbacks: flip-block flip-inline`, `position-area: start end`, `anchor-name: --a, --b`, `columns: 2 10rem`, `image-rendering: pixelated`, `box-shadow: none`, `transform-style: preserve-3d`, `grid-template-columns: subgrid`, `transition: opacity 1s allow-discrete`, `linear()` easing functions, gradients such as `linear-gradient(in oklch, red, blue)`, and `calc-size()`. The CSS-wide keyword `revert-rule` is accepted for every property, and values that contain `if()` or `inherit()` are not checked. Values that only a specification draft defines are accepted too, even when no browser supports them yet.

  The rule now reports some invalid values that it accepted before: `anchor-name` and `anchor-scope` names without commas, such as `--a --b`, the undefined tactic `flip-end`, `position-area` pairs that mix coordinate systems, such as `left block-start`, and repeated keywords in `contain`.

- Updated dependencies:
  - @stillwind/config@0.15.5
  - @stillwind/native@0.15.5
  - @stillwind/projection@0.15.5

## 0.15.4

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.4
  - @stillwind/native@0.15.4
  - @stillwind/projection@0.15.4

## 0.15.3

### Patch Changes

- The types of `style()` and `style.css()` now require at least one argument, as `style.media()` and `style.when()` already do. `style()` without arguments and `style.css()` without arguments are type errors, because they produce no CSS. `style.css()` still accepts the options object as its only argument, such as `style.css({ template: "card" })`, which returns only the CSS of the template. A `style()` call that spreads an array variable, such as `style(...inputs)`, is now also a type error. The compiler already ignored such a spread and reported it with `invalid-style-input`. Spread an array literal instead.

- Updated dependencies:
  - @stillwind/config@0.15.3
  - @stillwind/native@0.15.3
  - @stillwind/projection@0.15.3

## 0.15.2

### Patch Changes

- `incompatible-property-value` now accepts `anchor()` and `anchor-size()` in arbitrary values where CSS Anchor Positioning allows them, also inside math functions. For example, `w-[anchor-size(width)]`, `ms-[anchor-size(inline)]`, `top-[anchor(bottom)]`, and `max-h-[calc(anchor-size(height)_-_1rem)]` are no longer reported. `anchor()` is accepted in inset properties, and `anchor-size()` in sizing, inset, and margin properties. Other properties, such as `padding`, still report these functions, and so do calls with invalid arguments.

- Updated dependencies:
  - @stillwind/config@0.15.2
  - @stillwind/native@0.15.2
  - @stillwind/projection@0.15.2

## 0.15.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.1
  - @stillwind/native@0.15.1
  - @stillwind/projection@0.15.1

## 0.15.0

### Minor Changes

- `style.recipe()` now accepts the configuration as its only argument, with the base styles in a `base` field, as in tailwind-variants: `style.recipe({ base: "rounded", variants: { … } })`. With `slots`, `base` adds styles to the `base` slot. Previously the compiler read such an object as the base and reported an unrelated `invalid-recipe-input` finding. A configuration that follows a separate base argument cannot have `base`: `invalid-recipe-config` reports it, and TypeScript rejects it.

- Vite builds now emit Stillwind stylesheets only from the client environment, which plans them for the whole application, including the producers that server environments render, so server-rendered pages and client chunks load the same stylesheets instead of two versions of them. Server code can import the final manifest from `virtual:stillwind/manifest` and declare its type with `/// <reference types="@stillwind/integration/manifest" />`. This works when the framework builds the server first, as SvelteKit and Astro do, and all environments build in one process. A server producer that the build finds only after the client has planned the stylesheets has no styles, and the build warns about it. `stillwind-manifest.json` now uses version 2, whose `modules` keys are source paths relative to the project root without bundler queries, so `stylesheetLinks` from `stillwind/css` selects a file and all of its query copies by its path.

- Lint messages for `style()` inputs that cannot compile now name a fix for the way the input is written. `invalid-style-input` tells you to store a `style()` result instead of a variable that holds utility text, to pass props and imported classes in a `class` field or with `style.forward()`, to write lookup tables in the call, to write complete utility names instead of joining text with `+` or a template, and to apply a keyframes declaration with a use. A style object key that names a variant without its final `:`, such as `hover`, now suggests `hover:`. A computed key with a ref that is not called with a variant, a `style` key, `invalid-rule-group-input`, `unverified-style-base`, and `invalid-style-composition` also name a fix. `unknown-utility` now suggests the canonical name of a utility that has another name in Stillwind, such as `text-ellipsis` for `overflow-ellipsis`, even when `prefer-canonical-utilities` is off.

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.0
  - @stillwind/native@0.15.0
  - @stillwind/projection@0.15.0

## 0.14.0

### Minor Changes

- Two modules that build styles on bases from each other now compile when the styles themselves do not form a cycle. Previously this failed the build with SW11002, which is removed. Stillwind keeps one of the module orders, as it already did for files that import components from each other.

  `cyclic-style-order` now reports a cycle only when the files on it set the same property under the same CSS variants. A cycle between files that set different properties, such as mutually recursive `Tree` and `TreeItem` components, is no longer reported, because the order does not change any value. The finding now names the competing properties.

### Patch Changes

- `interfering-imported-style-base`, `ambiguous-style-base-order`, and `conflicting-provider-properties` no longer report a style that overrides a property of a style that it is built on. For example, `style(base, "p-4")` with an imported `base` that sets padding, and `style(base, "@container")` with a `base` that calls `asContainer()`, are no longer reported. Two bases are also no longer reported when one of them sets the property on top of a style that the other base is built on. These rules still report bases whose order the code does not decide.

- Stillwind now uses the CSS property data of `@webref/css` 8.8.0 instead of 8.7.8. Stillwind reads this data to know which CSS properties exist and which longhands a shorthand sets, so it decides with this data which declarations compete when styles are combined.

  The update adds these properties: `environment`, `environment-intensity`, `environment-map`, `environment-rotate`, `front-limit`, `inset-back`, `inset-bottom`, `inset-front`, `inset-left`, `inset-right`, `inset-top`, `overscroll-container-type`, `portal-action`, `portal-stage`, `portal-transform`, `position-context`, `spatial`, `text-autospace-size`, `z-align-items`, and `z-align-self`. For example, `inset-top` now competes with `top`.

- Updated dependencies:
  - @stillwind/config@0.14.0
  - @stillwind/native@0.14.0
  - @stillwind/projection@0.14.0

## 0.13.0

### Minor Changes

- When a file imports and uses a value from another file, such as a component, the CSS of the file that declares the value now comes first. A style that `src/App.tsx` passes to a component therefore wins over the component's own utilities, whether the style is written in the element's props, stored in a variable, or passed to a child element as with `asChild`. Previously, files without a base relationship were ordered by path, so such a style could lose to a component in `src/components/`. Imports through re-exporting files and through files without `style()` calls order files in the same way. The new `cyclic-style-order` lint rule reports files that import values from each other, so that both orders cannot hold.

- CSS `@variant` rules now accept `or(...)` variant alternatives, such as `@variant md:or(hover,focus) { ... }`.

- `@utility` and `@stillwind-utility` accept the `(exclusive)` header descriptor. For a named value, the first `(exclusive)` definition of a name whose `--value()` accepts the value decides the theme namespace or other source, and other `(exclusive)` definitions apply only when they read the value from the same source.

  Built-in utilities that read a value from several sources now resolve a named value as Tailwind CSS does. For example, when `@theme` defines both `--shadow-plain` and `--color-plain`, `shadow-plain` sets only the shadow, and `text-plain` sets only the color. This applies to `shadow-*`, `inset-shadow-*`, `drop-shadow-*`, `text-shadow-*`, `text-*`, `decoration-*`, `ring-*`, `inset-ring-*`, `outline-*`, and the `border-*` utilities. Previously, such a utility set the declarations of every matching namespace. When a color token has a number as its name, such as `--color-2`, `border-2`, `ring-2`, `inset-ring-2`, and `outline-2` now set only the color, and `decoration-2` sets only the thickness.

  In the compiler's utility order, `outline-<number>`, `ring-<number>`, and `inset-ring-<number>` now follow the color utilities of the same root, and `decoration-<number>` now precedes them. `stillwind lint --fix` updates class lists that `prefer-sorted-utilities` reports.

- The new `partial-utility-override` lint rule reports a utility that overrides another utility of the same family but leaves some of its properties in place, such as `text-[0.8rem]` over `text-sm`, which keeps the line height of `text-sm`. tailwind-merge removes the whole overridden utility, so code migrated from `cn()` can look different. The rule checks utilities added to a base with `style(base, ...)`, utilities under a JavaScript condition, and variant options and compound values of `style.recipe()`.

  `conflicting-utilities` no longer reports a utility under a JavaScript condition that is written after the other utility, as in `style("p-2", wide && "p-4")`, because the conditional utility overrides the other one when the condition is true, as the code shows.

- `style.recipe()` accepts `slots` and `compoundSlots` in the format of tailwind-variants. With `slots`, the factory returns one function for each slot, such as `const { base, icon } = card({ size })`, and each function returns props for that element. Option values and compound `class` values can set styles for several slots with an object such as `{ base: "p-2", icon: "size-3" }`. A slot function accepts its own classes, option values for that slot only, and a `style.forward()` value.

- `style.forward()` passes the class and style props that a component receives to the `style()` call of its element, as in `style("rounded p-4", style.forward({ className, style }))`. The forwarded classes come after the component's classes, and the forwarded inline style and custom properties replace the component's ones. A `style.recipe()` factory takes a `style.forward()` value as its second argument. The React, Preact, Solid, Qwik, Vue, Svelte, and Astro entrypoints provide it.

- `style.cva()` is now `style.recipe()`. The configuration and the returned factory do not change. Replace each `style.cva(` call with `style.recipe(`. The lint rules `invalid-cva-config` and `invalid-cva-input` are now `invalid-recipe-config` and `invalid-recipe-input`, so rename them in your lint configuration too. The old names are no longer accepted.

- The new `utility-class-selector` lint rule reports variant selectors that test the `class` attribute for a utility name, such as `[&_svg:not([class*='size-'])]:size-4` in shadcn/ui components or `[&.border-b]:pb-6`. Stillwind writes generated class names, so these tests do not see the utilities of an element, and a default such as the icon size replaces the size that the element sets. For the default-size form, the automatic fix gives the rule zero specificity with `:where()`, such as `[:where(&_svg)]:size-4` or `[:where(&>svg)]:size-8` for `*:[svg:not([class*=size-])]:size-8`, so a class on the element that sets the same property wins.

### Patch Changes

- A `style()` call that is the body of an arrow function, such as `(className) => style("p-4", { class: className })` or Vue's `computed(() => style("p-4"))`, now compiles to valid JavaScript. Previously, the compiled object literal was read as a block, so the build failed.

- The integration guide now lists the converter packages that Vue, Svelte, and Astro components need, such as `svelte2tsx` for Svelte. Package managers do not install these optional peer dependencies automatically.

- Standard CSS keywords, function names, and at-rule names in arbitrary values and authored CSS now match ASCII case-insensitively, while custom `--` identifiers and function names remain case-sensitive. For example, values such as `INITIAL`, `AUTO`, `CALC(1PX + 2px)`, `VAR(--space)`, `LIGHT-DARK(red, blue)`, and `@PROPERTY` rules are now recognized as standard CSS syntax.

- Plugin utilities, such as Iconify icons, are now defined for the candidates that style inputs use, instead of for candidate-like text anywhere in a module. An icon is no longer reported as `unknown-utility` when the same file contains a quote inside a regular expression literal, such as `/["']/`. Comments and unrelated strings no longer make the plugin define utilities.

- The generated CSS now declares a value from a `@theme inline` block when the CSS refers to it with `var()`, as Tailwind CSS does. For example, `rounded-[min(var(--radius-md),12px)]` with `--radius-md` in `@theme inline` now gets `--radius-md` in the theme layer, instead of an undefined variable and a border radius of `0`. Values from a `@theme reference` block are never declared.

- Analysis no longer prepares the TypeScript checker again each time CSS ordering reads a module that the analyzed files do not import for type information. `stillwind lint`, `fmt`, and `check` and the editor finish sooner in projects whose components are imported through other modules.

- Hover previews now parenthesize conditions by JavaScript operator precedence, so a condition such as `/[)(]/.test(value)` or `a ?? b` is shown correctly. Type checking also accepts producer calls whose argument list ends with a comment, such as `style.ref(value // note,` followed by a new line.

- Relationship variants such as `group-*` now apply each selector of a custom variant that lists several selectors. For example, with shadcn/ui's `@custom-variant data-disabled` that lists two `:where()` selectors, `group-data-disabled/checkbox:opacity-50` styles the descendants of `.group/checkbox` in both cases, and `repeated-nesting-selector` no longer reports it.

- `shadow-*`, `inset-shadow-*`, `drop-shadow-*`, and `text-shadow-*` utilities now use a theme value that is one `var()` reference as the shadow. For example, with `--shadow-surface: var(--surface-shadow)` in `@theme`, `shadow-surface` sets `--tw-shadow: var(--surface-shadow)`. Previously, when the theme also had `--color-surface`, the utility set only the shadow color, and the element had no shadow.

- Tailwind CSS plugins now split selectors, candidate modifiers, and arbitrary values, and reject invalid arbitrary values, by the same rules as Tailwind CSS. For example, a `,` inside `{}` no longer splits a value, and an arbitrary value with an unbalanced `)` or `]` is rejected. A theme value that refers to its own variable through `--name(...)` or a nested `var()` fallback is now also kept out of the generated variable declarations.

- Vue templates can now pass `style()` to a component element, as in `<Button v-bind="style('p-4')">` or `<Button :class="style('p-4').class">`. Previously, the build failed with SW31009.

- Updated dependencies:
  - @stillwind/config@0.13.0
  - @stillwind/native@0.13.0
  - @stillwind/projection@0.13.0

## 0.12.0

### Minor Changes

- Added project-scoped `hooks` (`defineHook` and `AnalysisHook` from `stillwind/config` and `@stillwind/config`) for in-memory formatting in `stillwind fmt` and `stillwind check`. Hooks support `setup`, `teardown`, and per-file `format` callbacks so formatters such as Oxfmt run after Stillwind utility sorting in one pass, including `--check`. `stillwind info` now also lists configured hook names.

### Patch Changes

- The `stillwind` package now bundles `docs/llms.txt`, a single-file index of all bundled Markdown documentation pages with relative paths and descriptions, and updates `AGENTS_TEMPLATE.md` and `skills/stillwind/SKILL.md` so coding agents can look up design-system tokens, utilities, and generated CSS without broken cross-skill links. The public `style()` overload now appears before the internal checker overload so TypeScript diagnostics report the public signature first. `stillwind inspect` now prints `docs:` lines for findings in text output, matching `stillwind lint`.

- Bundled Markdown pages under `node_modules/stillwind/docs/` now include a top-level `## Contents` section on long reference pages for faster section navigation, and a package-manager substitution note on pages whose shell examples use `vp`.

- Added `stillwind check` and `stillwind check --fix` to run lint checks and utility sorting in a single analysis pass. `stillwind check` reports lint findings and files that need sorting without saving, and exits with `1` when errors or unsorted files remain. `stillwind check --fix` applies converged automatic fixes and utility sorting, saves changed files, and reports findings for the final sources. `@stillwind/analysis/node` exports the corresponding `check()` function, and `stillwind`'s agent instructions now recommend `stillwind check --fix`.

- `stillwind utilities` and `stillwind variants` now accept `--names-only` to list matching names without formatting CSS previews. Pattern searches in `stillwind utilities` now also include placeholder patterns for functional utilities' non-enumerable domains, such as `p-<number>` and `p-[<length-percentage>]` (`kind: "pattern"` in JSON). `stillwind theme` now includes resolved values for tokens that reference other theme variables (`resolvedValue` in JSON, and inline comments in text output).

- Diagnostic actions in CLI output now distinguish automatic fixes from manual suggestions (`actions[].autofix`, `summary.autofixable`, and `(autofix)` / `(suggestion)` labels in text output), and the `--fix` hint is shown only when automatic fixes are available. `stillwind inspect` now explains why no previews were returned (`emptyReason`: `no-styles`, `line-out-of-range`, `column-out-of-range`, or `no-match-at-position`). Uncompiled runtime placeholder errors for every `style.*` macro now include guidance on build integration ordering and `docs/integrations.md`.

- Make CLI and build output easier to read. `stillwind --help` now highlights headings and options, lists `--format files` only for `stillwind fmt`, and suggests valid commands and `--help` for an unknown command or option. Text output colors file paths, codes, `note:`, `help:`, and `docs:` labels, shows `[project N]` only when results come from several projects, and gives `stillwind inspect` diagnostics the same colors and docs links. Compiler and lint messages no longer show internal byte offsets or debug values, name the conflicting framework and source format for `SW02001`, show the rejected prefix for `SW01001`, and use consistent punctuation and backticks. Unterminated blocks, nesting overflows, and syntax errors in CSS now point at the failing character instead of the whole stylesheet. When the failing CSS has no document URI, such as CSS that a plugin generates, the error message names that source and the byte offset. Vite reports compile errors in the error overlay with a clickable location and a code frame, and build warnings use the `stillwind: <rule>: <message> (<path>:<line>:<column>)` form.

- Updated dependencies:
  - @stillwind/config@0.12.0
  - @stillwind/native@0.12.0
  - @stillwind/projection@0.12.0

## 0.11.0

### Patch Changes

- A module can now re-export its CSS value from `stillwind/module-css`, for example with `export { css as toolbarCss } from "stillwind/module-css"` or `export * from "stillwind/module-css"`, and can load it with `import("stillwind/module-css")`. The compiler replaces the requested module with the module's compiled CSS, in the same way as an `import`. Before this fix, these forms loaded the source placeholder, which throws at runtime. Type-only re-exports and `typeof import()` types stay unchanged.

- Updated dependencies:
  - @stillwind/config@0.11.0
  - @stillwind/native@0.11.0
  - @stillwind/projection@0.11.0

## 0.10.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.10.1
  - @stillwind/native@0.10.1
  - @stillwind/projection@0.10.1

## 0.10.0

### Minor Changes

- Add the `ignoredUtilities` option to the `conflicting-utilities` lint rule. List utility name globs, such as `["btn"]`, and the rule stops reporting pairs that include a matching utility. Other pairs are still reported, so a component library base class such as daisyUI `btn` can be combined with `btn-outline` while `btn-outline btn-ghost` is still reported. Variants and the `!` modifier are ignored when the rule matches a name.

### Patch Changes

- `conflicting-utilities` notes now name logical corner utilities, such as `rounded-ss-lg` for `rounded-tl-lg`, when a physical corner utility overlaps a logical one.

- `prefer-logical-properties` no longer reports a rule that sets every physical property of a group to one value, such as `size-6`, which sets `width` and `height` to the same value. The result does not depend on the writing mode, as for `p-4`. A utility that sets `width` and `height` in different rules is still reported.

- Design-system queries and editor previews now show utilities whose CSS has an empty declaration after a nested `@scope` block, such as daisyUI `join`. Before this fix, `stillwind utilities join` and a `*` utility listing for a daisyUI project failed with `CSS parse failed: Unexpected end of input`.

- Updated dependencies:
  - @stillwind/config@0.10.0
  - @stillwind/native@0.10.0
  - @stillwind/projection@0.10.0

## 0.9.0

### Minor Changes

- Astro components are now converted to TSX for analysis with `@astrojs/astro2tsx`, the converter that the Astro language server uses, instead of `@astrojs/compiler`. For Astro support, install `@astrojs/astro2tsx` `^0.1.4`. Stillwind no longer uses `@astrojs/compiler`.

  Analysis now finds frontmatter in the same places as the Astro 7 build. A `---` fence that follows template text, such as an HTML comment, is template text and does not start frontmatter.

- Type facts now come from [tsrs](https://github.com/oxc-project/tsrs), a Rust port of the TypeScript 7.1 beta checker, instead of TypeScript 7.0. Edits that need type information finish faster. Stillwind no longer installs `typescript` 7.

### Patch Changes

- Update Tailwind CSS compatibility to 4.3.5, preserve empty variable fallbacks, and improve group and peer selectors and Safari property fallbacks.

- Documentation examples now declare component-specific refs, keyframes, and view transitions inside the component that uses them.

- Each published npm package and the VS Code extension now include `CHANGELOG.md`, so you can read the release notes of the installed version in `node_modules` or on the extension page.

- Updated dependencies:
  - @stillwind/config@0.9.0
  - @stillwind/native@0.9.0
  - @stillwind/projection@0.9.0

## 0.8.0

### Minor Changes

- `conflicting-utilities` findings now explain the overlap. When the utilities are a shorthand and a longhand that it covers, such as `m-0 mb-4`, a note names the `allowShorthandOverrides` option. When a physical and a logical property overlap only in some writing modes, such as `px-2 pt-2`, a note names their logical group.

- When a physical utility conflicts with a logical utility, the `conflicting-utilities` finding shows how to use logical properties for both: it names a logical utility from your design system that writes the same value, such as `ms-4` for `ml-4` in `mx-auto ml-4`. When `writingModes` includes a vertical writing mode, as in the `stylistic` preset, it also names `pbs-2` for `pt-2` in `px-2 pt-2`. The suggestion uses the sides of horizontal left-to-right writing modes, appears only when `writingModes` includes `horizontal-tb`, and does not recommend logical properties over physical ones.

- Compiled code now imports its helpers from `stillwind/runtime`, or from `stillwind/runtime/development` in development builds. A module that uses several frameworks' macros imports each shared helper once. The `stillwind/runtime/class-object`, `stillwind/runtime/class-string`, `stillwind/runtime/class-name-object`, and matching `-development` entrypoints are removed. Recompile code that was compiled with an earlier version, because it imports these removed entrypoints.

- Add `style.when(variants)`, which stores a variant sequence such as `card("hover").in(list)`, `card.at("width >= 40rem")`, or `"hover:md"` in a variable. Use the variable as a computed key in `style()`, as a variant segment in a utility template, or in another `style.when()`, so several elements can share a ref condition without repeating it. Stored variants can be exported and imported. The new `invalid-stored-variant` lint rule reports an argument that is not a variant sequence and a use that can refer to several stored variants.

- Add the `or(...)` variant, which applies a utility when any of its comma-separated variant sequences matches. `or(hover,md:focus):p-4` means `hover:p-4 md:focus:p-4`, so each sequence keeps its own CSS order and lint findings. It works in utility strings, object keys of `style()` and `style.css()`, ref conditions such as `card("or(hover,focus-within)")`, and view-transition definitions. Design systems can declare the same behavior under another name with `@stillwind-variant name\(*\) (value: [variant-list]) { @stillwind-intrinsic builtin-or-variant; }`. `style.when()` now accepts several arguments and stores them as alternatives, which can include ref conditions and container queries, such as `style.when("hover", card("focus-within"))`.

- Export `StyleResultOf` from each framework entrypoint, such as `stillwind/react`. TypeScript can now emit declaration files for modules that export a `style()` result, for example with `declaration: true` or the `dts` option of `vp pack`. Before, this failed with TS2883 because the type of the result could not be named from a public entrypoint.

- `conflicting-utilities` has a `writingModes` option that lists the writing modes in which a physical utility and a logical utility are compared: `horizontal-tb`, `vertical-rl`, and `vertical-lr`. The default is `["horizontal-tb"]`, so `px-2 pt-2` is no longer reported, because the two utilities set different sides in horizontal text. `mx-auto ml-4` is still reported. The `stylistic` preset lists all three writing modes. Add `vertical-rl` or `vertical-lr` if your pages use vertical text.

### Patch Changes

- `conflicting-utilities` no longer reports a font size utility together with a `leading-*` utility, such as `text-sm leading-relaxed`. The font size utility reads the line height that the `leading-*` utility sets, so the result does not depend on their order.

- `ambiguous-style-base-order` and `interfering-imported-style-base` findings now include a note that reordering the `style()` arguments does not change which declaration wins. Fix these findings by building the overriding style on the other style or by removing the property from one of them.

- `conflicting-utilities` no longer reports a side utility together with a style utility that sets its style, such as `border-t border-dashed` or `divide-y divide-dashed`. The result of these pairs does not depend on their order.

- Updated dependencies:
  - @stillwind/config@0.8.0
  - @stillwind/native@0.8.0
  - @stillwind/projection@0.8.0

## 0.7.0

### Minor Changes

- `style.css()` now returns a minified stylesheet without the Stillwind and Tailwind license comments, so the strings in your bundle are smaller. The string still applies the same styles.

### Patch Changes

- Rules that a Tailwind CSS JavaScript plugin nests inside `@scope` within a selector, such as `@scope (&)`, now stay inside the `@scope` block, as the same rules in a CSS `@utility` do. Previously, each nested selector moved into the `@scope` prelude, so a selector that used `:scope` matched the document root instead of the scoping root and the rule never applied. For example, daisyUI's `join` lost the radius of its outer corners.

  A plugin that passes `addUtilities()` or `addComponents()` an `@scope` rule outside any selector, such as `{ "@scope (.theme)": { ".item": { … } } }`, now fails with an error. Previously, Stillwind generated CSS that styled other elements than Tailwind CSS does, without a diagnostic.

- Astro components whose frontmatter ends with a `//` line comment now pass `stillwind lint` and the build. Previously, such components failed with SW31005 ("Astro frontmatter coordinates do not match source"), so a trailing comment such as `// TODO` or a tool directive could fail the whole site build.

- The npm package page now shows that each package includes TypeScript declarations. Packages without a root JavaScript entry declare an empty root module, so TypeScript setups that ignore `exports` report a missing export instead of resolving unrelated types.

- Updated dependencies:
  - @stillwind/config@0.7.0
  - @stillwind/native@0.7.0
  - @stillwind/projection@0.7.0

## 0.6.0

### Minor Changes

- An `@import` inside a style rule, or inside a `@layer`, `@supports`, `@media`, or other conditional group, now inlines the imported stylesheet in place, as Tailwind CSS v4 does. For example, `.widget { @import "stillwind/preflight.css"; }` applies the reset only to the descendants of `.widget`. Previously, the compiled CSS kept the raw `@import`, and browsers ignored it. Only plain CSS can be imported inside a style rule: when the imported file or its imports contain a definition, `@stillwind-slot`, or a `@layer` statement, such as `stillwind` itself, the import is left out. `invalid-css-import` reports that import and an unresolved nested import at their source locations.

  A definition such as `@utility` or `@theme`, a Tailwind statement such as `@plugin`, or a `@layer` statement written inside a style rule is now ignored and reported by `invalid-css-directive`. Previously, a nested `@utility` was registered while a nested `@theme` was not, the raw at-rules stayed in the compiled CSS, and a nested `@layer` statement failed the build with a parse error.

### Patch Changes

- The migration guides now describe how to check a migration: compare the computed styles of the migrated components in the old and new builds with a browser console function. The `migrate-to-stillwind` skill now asks agents to run this comparison for each theme and breakpoint and to report each difference.

- A `@variant` block in the body of a `@utility` now applies its variants, as it does in a style rule. Directly in the body, the variants apply to the element that uses the utility. Inside a nested rule, they apply to that rule's selector. Previously, the compiled CSS kept the raw `@variant` rule, and browsers ignored those styles. `prefer-variant-directive` now also reports conditions in `@utility` bodies that a variant can replace.

- The packages now have npm keywords, so the npm search, the Astro integrations library, and other directories that read `keywords` can find them by the frameworks, build tools, and editors that they support. Each package description now states what the package does and which tools it supports.

- Updated dependencies:
  - @stillwind/config@0.6.0
  - @stillwind/native@0.6.0
  - @stillwind/projection@0.6.0

## 0.5.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.5.0
  - @stillwind/native@0.5.0
  - @stillwind/projection@0.5.0

## 0.4.1

### Patch Changes

- This release publishes the changes listed for 0.4.0. Version 0.4.0 was not published to npm or the VS Code extension marketplaces.

- Updated dependencies:
  - @stillwind/config@0.4.1
  - @stillwind/native@0.4.1
  - @stillwind/projection@0.4.1

## 0.4.0

### Patch Changes

- Arbitrary properties that use `--if()`, such as `[color:--if(--on,red,blue)]`, no longer report `incompatible-property-value` when the property accepts both branches. The rule still reports a branch that the property rejects.

- `if()` variants now work in `style.css()`. The returned string no longer contains an internal at-rule that kept browsers from applying the conditional rule.

- Variants that test a shadow host now match. `host:hover:`, `hover:` with `selector: ":host"`, and `@apply hover:flex` inside `:host` generate `:host()` forms that browsers accept. The new `unmatched-host-selector` rule reports variants such as `host:in-[.page]:`, which read elements outside the shadow tree and cannot match.

- Arbitrary properties whose name is not a CSS property name, such as `[&:focus]`, `[:focus]`, and `[1:2]`, now report `invalid-utility` and emit no CSS. Add a utility after a variant, as in `[&:focus]:flex`, to style with a selector.

- The license comment at the start of generated CSS now shows the installed Stillwind version.

- The bundled `docs/utilities.md` page is now `docs/utilities-and-variants.md`, and the website page moved to `/docs/utilities-and-variants`. The lookup on the website page now also finds variants by name or by part of their CSS, such as `:hover` or `media hover`.

- Updated dependencies:
  - @stillwind/config@0.4.0
  - @stillwind/native@0.4.0
  - @stillwind/projection@0.4.0

## 0.3.0

### Minor Changes

- The `recommended` preset now reports `unknown-utility` and `unknown-variant` as errors, so `stillwind lint` fails on a misspelled utility or variant. Set a rule to `warn` in `lint.rules` to keep the previous severity.

  `prefer-explicit-nesting-selector` is now `implicit-nesting-selector`, and its category changes from `style` to `hazard`. Update the rule name in `lint.rules` and in `swlint-*` comments.

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.3.0
  - @stillwind/native@0.3.0
  - @stillwind/projection@0.3.0

## 0.2.0

### Minor Changes

- The editor now finds the nearest `stillwind.config.*` from each opened file, so a monorepo works without a configuration file at its root.

- Reference configuration files, directories, and globs from `projects`, so each package in a monorepo can keep its own `stillwind.config.ts`.

- Import a file from `stillwind/logical/` after `stillwind` to make built-in axis utilities follow the writing direction, as `px-*` and `py-*` do. `overflow.css`, `overscroll.css`, `divide.css`, `snap.css`, and `resize.css` cover `overflow-x-*`, `overflow-y-*`, `overscroll-x-*`, `overscroll-y-*`, `divide-y-*`, `snap-x`, `snap-y`, `resize-x`, and `resize-y`. `prefer-logical-properties` no longer reports the `overflow`, `overscroll`, and `divide` utilities that these files change.

### Patch Changes

- `prefer-canonical-utilities` no longer replaces one theme token with another that only has the same value, such as `w-96` with `w-sm`. Fixed values now prefer spacing multiples, such as `w-112` for `w-[448px]`, and stay as written when several unrelated named tokens match.

- `prefer-logical-properties` no longer reports a shorthand that gives both axes the same value, such as `overflow-hidden` or `truncate`, and it no longer reports `sr-only` or `not-sr-only`, whose declarations you cannot change. `no-restricted-length-units` also skips `sr-only` by default.

- The Linux native bindings now load on glibc 2.17 and later. They previously failed to load on systems older than glibc 2.35, such as Debian 11 and Red Hat Enterprise Linux 9.

- `prefer-logical-properties` now reports physical declarations that it previously missed: shorthands for some sides with any value, such as `[border-top:var(--border)]` and `[border-left-radius:1px]`, and shorthands with different values for each side, such as `[padding:var(--a)_1rem]` and `[size:10px_20px]`.

- The editor now shows a configuration error on the configuration file instead of on every open document.

- `prefer-canonical-utilities` no longer rewrites an arbitrary value that starts and ends with separate function calls, such as `grid-cols-[var(--sidebar)_minmax(0,1fr)]`, into broken classes. `stillwind lint --fix` now keeps these values as written.

- Updated dependencies:
  - @stillwind/config@0.2.0
  - @stillwind/native@0.2.0
  - @stillwind/projection@0.2.0

## 0.1.0

### Patch Changes

- Release the first version of Stillwind.

- Updated dependencies:
  - @stillwind/config@0.1.0
  - @stillwind/native@0.1.0
  - @stillwind/projection@0.1.0
