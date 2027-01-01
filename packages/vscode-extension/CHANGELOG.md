# @stillwind/vscode-extension

## 0.21.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.21.0
  - @stillwind/config@0.21.0
  - @stillwind/host@0.21.0
  - @stillwind/language-server@0.21.0
  - @stillwind/native@0.21.0

## 0.20.2

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.20.2
  - @stillwind/config@0.20.2
  - @stillwind/host@0.20.2
  - @stillwind/language-server@0.20.2
  - @stillwind/native@0.20.2

## 0.20.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.20.1
  - @stillwind/config@0.20.1
  - @stillwind/host@0.20.1
  - @stillwind/language-server@0.20.1
  - @stillwind/native@0.20.1

## 0.20.0

### Minor Changes

- `conflicting-utilities` names the utility that has no effect when the other one overrides everything that it sets, as in "`mb-2` has no effect, because `heading-row` overrides it". A note describes how to remove it or how to let it override the other utility. When both utilities have an effect, the message names only the overlapping properties, as before.

### Patch Changes

- The fix of `prefer-canonical-utilities` no longer removes a utility that another one overrides with a different value. Before, `stillwind lint --fix` changed `mb-2 mb-4` to `mb-4`, which also removed the `conflicting-utilities` finding. Now both utilities stay, and `conflicting-utilities` reports them. Utilities that do not conflict are still combined, such as `w-4 h-4` into `size-4`.

- `conflicting-utilities` compares the declarations that a `@utility` adds with `@apply` and `@variant`. For example, it reports `style("heading-row mb-2")` when `heading-row` contains `@apply mb-4`. Before, it compared only the declarations written directly in the definition. In stylesheets, the rule also compares the nested rules of the utilities in an `@apply` statement. Projects can see new findings.

  `missing-view-transition-name` no longer reports a style whose `view-transition-name` comes from a utility that a `@utility` applies.

- The `preview` setting of a project in `stillwind.config.ts` now takes effect. Previously, configuration loading rejected every value with `Invalid key`. Use it to select the comments that CSS previews show after values in editors and in the output of the `inspect`, `utilities`, and `variants` commands.

- Updated dependencies:
  - @stillwind/analysis@0.20.0
  - @stillwind/config@0.20.0
  - @stillwind/host@0.20.0
  - @stillwind/language-server@0.20.0
  - @stillwind/native@0.20.0

## 0.19.1

### Patch Changes

- Completion opens quickly after a space or a variant such as `hover:`. The list contains the variants and the first 500 utilities until you type part of a utility name, and then every matching utility. This also applies to `@apply`. With the full utility registry, the list opens in about 0.1 seconds instead of 6 to 7 seconds.

- Hover, completion, and colors answer much sooner after an edit in a large project. The language server now resolves the imports of all source files together when an editor request arrives before diagnostics. After an edit, it queries TypeScript again only for the edited file and the files that import it. A change to a closed source file, such as one that a formatter or another tool writes, no longer restarts the whole analysis. In a SvelteKit application where 256 source files are analyzed together, a completion after one typed character takes about 1 second instead of about 30 seconds.

- Hover, completion, and diagnostics answer sooner after an edit of a stylesheet, and after a document closes. The language server keeps the TypeScript results of the source files, because a stylesheet does not change them. In a SvelteKit application where 256 source files are analyzed together, a hover after a stylesheet edit takes about 1.2 seconds instead of 3 seconds.

- The language server ignores content changes of existing files that no analysis has read, such as a closed test file that another tool writes. Each change of such a file in the configured `files` restarted the analysis, which took about 3 seconds in a large SvelteKit application.

- Updated dependencies:
  - @stillwind/analysis@0.19.1
  - @stillwind/config@0.19.1
  - @stillwind/host@0.19.1
  - @stillwind/language-server@0.19.1
  - @stillwind/native@0.19.1

## 0.19.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.19.0
  - @stillwind/config@0.19.0
  - @stillwind/host@0.19.0
  - @stillwind/language-server@0.19.0
  - @stillwind/native@0.19.0

## 0.18.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.18.0
  - @stillwind/config@0.18.0
  - @stillwind/host@0.18.0
  - @stillwind/language-server@0.18.0
  - @stillwind/native@0.18.0

## 0.17.3

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.3
  - @stillwind/config@0.17.3
  - @stillwind/host@0.17.3
  - @stillwind/language-server@0.17.3
  - @stillwind/native@0.17.3

## 0.17.2

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.2
  - @stillwind/config@0.17.2
  - @stillwind/host@0.17.2
  - @stillwind/language-server@0.17.2
  - @stillwind/native@0.17.2

## 0.17.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.1
  - @stillwind/config@0.17.1
  - @stillwind/host@0.17.1
  - @stillwind/language-server@0.17.1
  - @stillwind/native@0.17.1

## 0.17.0

### Minor Changes

- Browser projects now take type facts from the TypeScript 7.1.2 checker, the same checker that Node projects use through tsrs, instead of from TypeScript 6. The checker runs in the experimental TypeScript WebAssembly reactor, so the web version of the VS Code extension downloads about 10 MB more when it first checks types. `BrowserTypeFactsService` queries now return promises. `BrowserProject` and `BrowserAnalysisWorkspace` accept a `typescript` option that loads the reactor. Without that option, browser type facts need the `@typescript/typescript-wasip1-wasm` and `typescript` packages, both at version 7.1.2. The standard library declarations no longer need to be in the virtual files.

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.17.0
  - @stillwind/config@0.17.0
  - @stillwind/host@0.17.0
  - @stillwind/language-server@0.17.0
  - @stillwind/native@0.17.0

## 0.16.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.16.0
  - @stillwind/config@0.16.0
  - @stillwind/host@0.16.0
  - @stillwind/language-server@0.16.0
  - @stillwind/native@0.16.0

## 0.15.5

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.5
  - @stillwind/config@0.15.5
  - @stillwind/host@0.15.5
  - @stillwind/language-server@0.15.5
  - @stillwind/native@0.15.5

## 0.15.4

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.4
  - @stillwind/config@0.15.4
  - @stillwind/host@0.15.4
  - @stillwind/language-server@0.15.4
  - @stillwind/native@0.15.4

## 0.15.3

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.3
  - @stillwind/config@0.15.3
  - @stillwind/host@0.15.3
  - @stillwind/language-server@0.15.3
  - @stillwind/native@0.15.3

## 0.15.2

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.2
  - @stillwind/config@0.15.2
  - @stillwind/host@0.15.2
  - @stillwind/language-server@0.15.2
  - @stillwind/native@0.15.2

## 0.15.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.1
  - @stillwind/config@0.15.1
  - @stillwind/host@0.15.1
  - @stillwind/language-server@0.15.1
  - @stillwind/native@0.15.1

## 0.15.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.15.0
  - @stillwind/config@0.15.0
  - @stillwind/host@0.15.0
  - @stillwind/language-server@0.15.0
  - @stillwind/native@0.15.0

## 0.14.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.14.0
  - @stillwind/config@0.14.0
  - @stillwind/host@0.14.0
  - @stillwind/language-server@0.14.0
  - @stillwind/native@0.14.0

## 0.13.0

### Patch Changes

- `prefer-canonical-utilities` no longer suggests a replacement that matches only for the current theme values. For example, it no longer suggests `rounded-md` for `rounded-[min(var(--radius-md),10px)]`, because the two differ when `--radius-md` is larger than `10px`.

  It also no longer uses the built-in value of `--radius` for a theme value that refers to `var(--radius)`, because the generated CSS does not declare that value. For example, with `--radius-lg: var(--radius)` in `@theme inline` and `--radius` declared in `:root`, it no longer suggests `rounded-lg` for `rounded-[4px]`.

- Updated dependencies:
  - @stillwind/analysis@0.13.0
  - @stillwind/config@0.13.0
  - @stillwind/host@0.13.0
  - @stillwind/language-server@0.13.0
  - @stillwind/native@0.13.0

## 0.12.0

### Patch Changes

- Make editor integrations clearer. The VS Code extension shows a Stillwind status bar item that tells whether the project's `@stillwind/cli` or the bundled language server runs, and opens the output channel on click. A change to `stillwind.configFile` restarts the language server. **Stillwind: Sort Utilities** reports in the status bar when the utilities are already sorted. Stillwind at-rules in CSS files show descriptions and syntax on hover and in completion, and the Command Palette no longer lists internal commands. Diagnostics use `stillwind` as their source, and add the project path only when several projects report on the same file. Color utilities complete with color swatches, completion lists report when the catalog has more entries than they show, resolved completions keep their detail, Quick Fixes link to their diagnostics and mark the primary fix as preferred, and hovers name the project only when several projects give different results. The Prettier `stillwindConfig` option describes every `stillwind.config.*` format.

- Updated dependencies:
  - @stillwind/analysis@0.12.0
  - @stillwind/config@0.12.0
  - @stillwind/host@0.12.0
  - @stillwind/language-server@0.12.0
  - @stillwind/native@0.12.0

## 0.11.0

### Minor Changes

- Editors now show hover previews for ref variants, such as `trigger("hover:")`, ``trigger`hover:` ``, `trigger.at("width >= 40rem")`, and `trigger.in(card)`, when they are used in `style()`. The preview shows the generated selector or container query of the variant, and it appears wherever the cursor is in the variant expression. Completion suggests variants in the text of a ref call or tag. In a utility template such as `` `${trigger("hover:")}:block` ``, the utility after the substitution now has a hover preview that includes the substituted variant.

- Editors now show hover previews and completions for variant keys, such as `"hover:"` in `style({ "hover:": "block" })`, including nested keys and the keys in `style.css()` and `style.cva()` inputs. The arguments of `style.when()` get the same hover previews and completions. A hover preview shows the selectors and conditions that the variants add, including the variants of enclosing keys. Completion suggests only variants, also while the key is still incomplete.

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.11.0
  - @stillwind/config@0.11.0
  - @stillwind/host@0.11.0
  - @stillwind/language-server@0.11.0
  - @stillwind/native@0.11.0

## 0.10.1

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.10.1
  - @stillwind/config@0.10.1
  - @stillwind/host@0.10.1
  - @stillwind/language-server@0.10.1
  - @stillwind/native@0.10.1

## 0.10.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.10.0
  - @stillwind/config@0.10.0
  - @stillwind/host@0.10.0
  - @stillwind/language-server@0.10.0
  - @stillwind/native@0.10.0

## 0.9.0

### Patch Changes

- Each published npm package and the VS Code extension now include `CHANGELOG.md`, so you can read the release notes of the installed version in `node_modules` or on the extension page.

- Updated dependencies:
  - @stillwind/analysis@0.9.0
  - @stillwind/config@0.9.0
  - @stillwind/host@0.9.0
  - @stillwind/language-server@0.9.0
  - @stillwind/native@0.9.0

## 0.8.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.8.0
  - @stillwind/config@0.8.0
  - @stillwind/host@0.8.0
  - @stillwind/language-server@0.8.0
  - @stillwind/native@0.8.0

## 0.7.0

### Patch Changes

- The npm package page now shows that each package includes TypeScript declarations. Packages without a root JavaScript entry declare an empty root module, so TypeScript setups that ignore `exports` report a missing export instead of resolving unrelated types.

- Updated dependencies:
  - @stillwind/analysis@0.7.0
  - @stillwind/config@0.7.0
  - @stillwind/host@0.7.0
  - @stillwind/language-server@0.7.0
  - @stillwind/native@0.7.0

## 0.6.0

### Patch Changes

- The VS Code extension now starts when you open a Vue, Svelte, or Astro file, even if the workspace root has no `stillwind.config.*`. Previously, a workspace with its configuration only in a subfolder got no diagnostics or completion in these files until a JavaScript, TypeScript, or CSS file was opened. The Marketplace and Open VSX listings now show keywords, a banner, and a description that names Tailwind CSS v4.

- Updated dependencies:
  - @stillwind/analysis@0.6.0
  - @stillwind/config@0.6.0
  - @stillwind/host@0.6.0
  - @stillwind/language-server@0.6.0
  - @stillwind/native@0.6.0

## 0.5.0

### Minor Changes

- The Stillwind output now shows the extension and bundled server versions, why the bundled server runs, which configurations opened and how long opening took, and the workspace folders without a configuration. Debug level shows the event that reloads configurations, and Error entries include stack traces for unexpected failures. A repeated editor request failure appears once until configurations reload. The Web extension now writes to the same output, including the number of captured workspace files.

  A configuration error now notifies once until the error ends, even when its message changes with each edit, and the notification is an error instead of a warning. When the project's `@stillwind/cli` fails to start, VS Code shows a warning that the bundled server runs instead. The new `stillwind.trace.server` setting selects the detail of the LSP trace, which the Stillwind output shows at Trace level.

- Color decorators now show two swatches, light then dark, for a utility or theme reference whose color uses `light-dark()` with different colors. The color picker does not edit these colors, because one color cannot replace both arguments.

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.5.0
  - @stillwind/config@0.5.0
  - @stillwind/host@0.5.0
  - @stillwind/language-server@0.5.0
  - @stillwind/native@0.5.0

## 0.4.1

### Patch Changes

- This release publishes the changes listed for 0.4.0. Version 0.4.0 was not published to npm or the VS Code extension marketplaces.

- Updated dependencies:
  - @stillwind/analysis@0.4.1
  - @stillwind/config@0.4.1
  - @stillwind/host@0.4.1
  - @stillwind/language-server@0.4.1
  - @stillwind/native@0.4.1

## 0.4.0

### Minor Changes

- Editors that support pull diagnostics, including VS Code, now show Stillwind diagnostics for the files in open tabs. A file that is not open no longer shows diagnostics from a file that imports it. Other editors keep receiving published diagnostics.

### Patch Changes

- The VS Code extension now analyzes Astro, Svelte, and Vue files in projects that do not install `@stillwind/cli`.

- On Windows, VS Code no longer opens console windows for the TypeScript checker.

- On Windows, hover previews and other editor features now work in a file that another open file imports.

- On Windows, diagnostics in a file that another open file imports no longer disappear when you open that file, and their quick fixes now apply.

- Declaration files such as `vite-env.d.ts` that match a `*.ts` glob in `files` no longer make `stillwind lint` fail or show an analysis error in the editor.

- The Stillwind output in VS Code no longer repeats Crashpad errors.

- Changes to files that analysis never read no longer interrupt it. Other changes to closed files refresh analysis without restarting it, so editor features stay available during builds.

- The VS Code extension now loads a configuration only when a tab shows a file that uses it. Files that other extensions open in the background no longer start analysis processes or report configuration errors.

- Updated dependencies:
  - @stillwind/analysis@0.4.0
  - @stillwind/config@0.4.0
  - @stillwind/host@0.4.0
  - @stillwind/language-server@0.4.0
  - @stillwind/native@0.4.0

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.3.0
  - @stillwind/config@0.3.0
  - @stillwind/host@0.3.0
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
  - @stillwind/config@0.2.0
  - @stillwind/host@0.2.0
  - @stillwind/language-server@0.2.0
  - @stillwind/native@0.2.0

## 0.1.0

### Patch Changes

- Updated dependencies:
  - @stillwind/analysis@0.1.0
  - @stillwind/config@0.1.0
  - @stillwind/host@0.1.0
  - @stillwind/language-server@0.1.0
  - @stillwind/native@0.1.0
