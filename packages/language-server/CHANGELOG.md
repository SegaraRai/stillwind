# @stillwind/language-server

## 0.21.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.21.0
  - @stillwind/native@0.21.0

## 0.20.2

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.20.2
  - @stillwind/native@0.20.2

## 0.20.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.20.1
  - @stillwind/native@0.20.1

## 0.20.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.20.0
  - @stillwind/native@0.20.0

## 0.19.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.19.1
  - @stillwind/native@0.19.1

## 0.19.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.19.0
  - @stillwind/native@0.19.0

## 0.18.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.18.0
  - @stillwind/native@0.18.0

## 0.17.3

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.3
  - @stillwind/native@0.17.3

## 0.17.2

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.2
  - @stillwind/native@0.17.2

## 0.17.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.1
  - @stillwind/native@0.17.1

## 0.17.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.0
  - @stillwind/native@0.17.0

## 0.16.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.16.0
  - @stillwind/native@0.16.0

## 0.15.5

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.5
  - @stillwind/native@0.15.5

## 0.15.4

### Patch Changes

- Type-aware analysis of Svelte and Astro components no longer slows down as a project grows. Before this change, Stillwind prepared the checker inputs of every component again each time it followed an import, and it resolved the Svelte declaration files again for each component. In one SvelteKit project with 157 files, `stillwind check` went from about 64 seconds to about 14 seconds.

- Updated dependencies:
  - @stillwind/analysis@0.15.4
  - @stillwind/native@0.15.4

## 0.15.3

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.3
  - @stillwind/native@0.15.3

## 0.15.2

### Patch Changes

- `stillwind check`, `stillwind fmt`, and the language server analyze component files such as Svelte, Vue, and Astro files much faster. Before this change, the time to map source positions grew with the square of the file's projection size. In one SvelteKit project with 155 files, `stillwind check` went from about 80 seconds to about 13 seconds.

- Updated dependencies:
  - @stillwind/analysis@0.15.2
  - @stillwind/native@0.15.2

## 0.15.1

### Patch Changes

- `stillwind lint` and `stillwind fmt` finish sooner, especially in projects with many source files. The analysis reuses import resolutions, type-checker results, and editor previews between the files of one run, and renders previews only for requests that show them. Loading a CSS graph with `@plugin` statements or a Tailwind CSS configuration is also faster, which shortens builds, development server startup, and the first editor analysis. Diagnostics, fixes, and formatting output are unchanged.

- Updated dependencies:
  - @stillwind/analysis@0.15.1
  - @stillwind/native@0.15.1

## 0.15.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.0
  - @stillwind/native@0.15.0

## 0.14.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.14.0
  - @stillwind/native@0.14.0

## 0.13.0

### Minor Changes

- CSS `@variant` rules now accept `or(...)` variant alternatives, such as `@variant md:or(hover,focus) { ... }`.

### Patch Changes

- Hover previews now annotate conditional utilities and recipe variants/slots with rule-leading comments, show scoped previews when hovering recipe slots, variant axes, variant options, compound entries, and style sub-expressions, and filter `recipe({ ... })` call previews by static arguments and `defaultVariants`.

- Hover previews now annotate `color-mix()` and `light-dark()` color equivalents, evaluate `calc()` with `rem` dimensions when `themeValues` is disabled and inside `@media` / `@container` preludes, display registered `@property` definitions on `@stillwind-require-properties` arguments, preview `style.when()`, `style.ref()`, and `style.recipe()` calls and their variable references, and display the resolved JavaScript string literal for `style.media()` calls and references.

- Hover previews in the language server now omit redundant empty `& {}` rules inside selector variants, trim trailing blank lines from CSS code blocks, annotate active theme declarations hovered in stylesheets, omit redundant hexadecimal comments on shorthand hex theme tokens, omit marker-class notes under enclosing variants, and avoid treating unrelated `.at()` and `.in()` calls as ref variants.

- Hover previews now parenthesize conditions by JavaScript operator precedence, so a condition such as `/[)(]/.test(value)` or `a ?? b` is shown correctly. Type checking also accepts producer calls whose argument list ends with a comment, such as `style.ref(value // note,` followed by a new line.

- Show marker documentation instead of a variant CSS block when hovering `style.ref()` declarations and ref marker references.

- Plugin catalog completions in stylesheets now find the `@apply` candidate or `@variant` sequence at the cursor from the CSS structure, so quotes or `;` inside an arbitrary value such as `content-['a;b']` no longer cut the candidate short, and text in comments and strings no longer triggers plugin lookups.

- Fix hover and completion previews for `if(...)`, `or(...)`, and `@scope` variants, and remove trailing spaces in `@starting-style` completion details.

- Variant hover and completion previews now mark where utility declarations or nested rules are inserted with `/* … */`.

- Updated dependencies:
  - @stillwind/analysis@0.13.0
  - @stillwind/native@0.13.0

## 0.12.0

### Patch Changes

- Make editor integrations clearer. The VS Code extension shows a Stillwind status bar item that tells whether the project's `@stillwind/cli` or the bundled language server runs, and opens the output channel on click. A change to `stillwind.configFile` restarts the language server. **Stillwind: Sort Utilities** reports in the status bar when the utilities are already sorted. Stillwind at-rules in CSS files show descriptions and syntax on hover and in completion, and the Command Palette no longer lists internal commands. Diagnostics use `stillwind` as their source, and add the project path only when several projects report on the same file. Color utilities complete with color swatches, completion lists report when the catalog has more entries than they show, resolved completions keep their detail, Quick Fixes link to their diagnostics and mark the primary fix as preferred, and hovers name the project only when several projects give different results. The Prettier `stillwindConfig` option describes every `stillwind.config.*` format.

- Updated dependencies:
  - @stillwind/analysis@0.12.0
  - @stillwind/native@0.12.0

## 0.11.0

### Minor Changes

- Editors now show hover previews for ref variants, such as `trigger("hover:")`, ``trigger`hover:` ``, `trigger.at("width >= 40rem")`, and `trigger.in(card)`, when they are used in `style()`. The preview shows the generated selector or container query of the variant, and it appears wherever the cursor is in the variant expression. Completion suggests variants in the text of a ref call or tag. In a utility template such as `` `${trigger("hover:")}:block` ``, the utility after the substitution now has a hover preview that includes the substituted variant.

- Editors now show hover previews and completions for variant keys, such as `"hover:"` in `style({ "hover:": "block" })`, including nested keys and the keys in `style.css()` and `style.cva()` inputs. The arguments of `style.when()` get the same hover previews and completions. A hover preview shows the selectors and conditions that the variants add, including the variants of enclosing keys. Completion suggests only variants, also while the key is still incomplete.

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.11.0
  - @stillwind/native@0.11.0

## 0.10.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.10.1
  - @stillwind/native@0.10.1

## 0.10.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.10.0
  - @stillwind/native@0.10.0

## 0.9.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.9.0
  - @stillwind/native@0.9.0

## 0.8.0

### Minor Changes

- `stillwind lint` prints a `docs:` line with the page that explains each finding, and the GitHub output includes it in the annotation. The language server links the code of each diagnostic to its page on the website.

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.8.0
  - @stillwind/native@0.8.0

## 0.7.0

### Patch Changes

- The npm package page now shows that each package includes TypeScript declarations. Packages without a root JavaScript entry declare an empty root module, so TypeScript setups that ignore `exports` report a missing export instead of resolving unrelated types.

- Updated dependencies:
  - @stillwind/analysis@0.7.0
  - @stillwind/native@0.7.0

## 0.6.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.6.0
  - @stillwind/native@0.6.0

## 0.5.0

### Minor Changes

- The Stillwind output now shows the extension and bundled server versions, why the bundled server runs, which configurations opened and how long opening took, and the workspace folders without a configuration. Debug level shows the event that reloads configurations, and Error entries include stack traces for unexpected failures. A repeated editor request failure appears once until configurations reload. The Web extension now writes to the same output, including the number of captured workspace files.

  A configuration error now notifies once until the error ends, even when its message changes with each edit, and the notification is an error instead of a warning. When the project's `@stillwind/cli` fails to start, VS Code shows a warning that the bundled server runs instead. The new `stillwind.trace.server` setting selects the detail of the LSP trace, which the Stillwind output shows at Trace level.

- Color decorators now show two swatches, light then dark, for a utility or theme reference whose color uses `light-dark()` with different colors. The color picker does not edit these colors, because one color cannot replace both arguments.

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.5.0
  - @stillwind/native@0.5.0

## 0.4.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.4.1
  - @stillwind/native@0.4.1

## 0.4.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.4.0
  - @stillwind/native@0.4.0

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.3.0
  - @stillwind/native@0.3.0

## 0.2.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.2.0
  - @stillwind/native@0.2.0

## 0.1.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.1.0
  - @stillwind/native@0.1.0
