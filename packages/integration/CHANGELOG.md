# @stillwind/integration

## 0.21.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.21.0
  - @stillwind/host@0.21.0
  - @stillwind/native@0.21.0
  - stillwind@0.21.0

## 0.20.2

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.2
  - @stillwind/host@0.20.2
  - @stillwind/native@0.20.2
  - stillwind@0.20.2

## 0.20.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.20.1
  - @stillwind/host@0.20.1
  - @stillwind/native@0.20.1
  - stillwind@0.20.1

## 0.20.0

### Patch Changes

- Projects that enable the TypeScript option `exactOptionalPropertyTypes` can pass `undefined` for optional settings in `stillwind.config.ts` and in the options of the build integrations and `@stillwind/plugin-iconify`, as in `important: production ? "#app" : undefined`. An `undefined` setting has the same effect as an omitted one. In these projects, webpack and Rspack configurations also accept `StillwindPlugin` without a type error.

  The functions in `naming` can return `undefined` to keep the default name without a type error. `withStillwind` from `@stillwind/integration/next` and `stillwindRules` from `@stillwind/integration/turbopack` omit `undefined` settings from the loader options, because Next.js rejects options that contain them.

- Updated dependencies:
  - @stillwind/config@0.20.0
  - @stillwind/host@0.20.0
  - @stillwind/native@0.20.0
  - stillwind@0.20.0

## 0.19.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.19.1
  - @stillwind/host@0.19.1
  - @stillwind/native@0.19.1
  - stillwind@0.19.1

## 0.19.0

### Patch Changes

- Builds, development servers, and `stillwind check` are faster in projects with many connected modules:

  - A build defines the plugin utilities of all source files together, such as the icons of `@stillwind/plugin-iconify`. Before, it compiled all earlier modules again for each module that used a new icon. When a plugin rejects a utility, the build fails only if it compiles a module that uses the utility.
  - Compilations of modules with the same dependencies share the search through these dependencies.
  - Changes to the theme and new plugin utilities compile the affected modules in parallel.

  In a SvelteKit application with about 470 source files, the production build took 20 seconds instead of 142 seconds.

- Updated dependencies:
  - @stillwind/config@0.19.0
  - @stillwind/host@0.19.0
  - @stillwind/native@0.19.0
  - stillwind@0.19.0

## 0.18.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.18.0
  - @stillwind/host@0.18.0
  - @stillwind/native@0.18.0
  - stillwind@0.18.0

## 0.17.3

### Patch Changes

- Vite builds of the same sources write the same revision to `stillwind-manifest.json` every time. With `emission: "split"`, the client chunks that load CSS contain this revision, so their content and file names also stay the same.

- Updated dependencies:
  - @stillwind/config@0.17.3
  - @stillwind/host@0.17.3
  - @stillwind/native@0.17.3
  - stillwind@0.17.3

## 0.17.2

### Patch Changes

- Builds emit the theme values that plugins define on demand, such as Iconify icon images, in one order whichever modules ask for them first, so the same sources build the same CSS and asset hashes every time.

- Updated dependencies:
  - @stillwind/config@0.17.2
  - @stillwind/host@0.17.2
  - @stillwind/native@0.17.2
  - stillwind@0.17.2

## 0.17.1

### Patch Changes

- Load development stylesheets faster on repeated requests and in projects with many fonts or images.

- Windows builds can reuse a project across client and server compilations when the bundler uses different path separators or drive letter casing for the same file.

- Updated dependencies:
  - @stillwind/config@0.17.1
  - @stillwind/host@0.17.1
  - @stillwind/native@0.17.1
  - stillwind@0.17.1

## 0.17.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.17.0
  - @stillwind/host@0.17.0
  - @stillwind/native@0.17.0
  - stillwind@0.17.0

## 0.16.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.16.0
  - @stillwind/host@0.16.0
  - @stillwind/native@0.16.0
  - stillwind@0.16.0

## 0.15.5

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.5
  - @stillwind/host@0.15.5
  - @stillwind/native@0.15.5
  - stillwind@0.15.5

## 0.15.4

### Patch Changes

- Type-aware analysis of Svelte and Astro components no longer slows down as a project grows. Before this change, Stillwind prepared the checker inputs of every component again each time it followed an import, and it resolved the Svelte declaration files again for each component. In one SvelteKit project with 157 files, `stillwind check` went from about 64 seconds to about 14 seconds.

- Updated dependencies:
  - @stillwind/config@0.15.4
  - @stillwind/host@0.15.4
  - @stillwind/native@0.15.4
  - stillwind@0.15.4

## 0.15.3

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.15.3
  - @stillwind/host@0.15.3
  - @stillwind/native@0.15.3
  - stillwind@0.15.3

## 0.15.2

### Patch Changes

- The Vite integration no longer blocks server-side rendering in a development server when a server environment scans its dependencies, such as the `ssr` environment of a SvelteKit 3 application with `optimizeDeps` discovery enabled. Previously, every server-rendered request timed out after 60 seconds. While the dependency scan of an environment is running, Stillwind now loads the design system without blocking the start of the environment, and the first transform waits for it.

- `stillwind check` and `stillwind lint` report a value that cannot be analyzed only once, as an execution failure of the file that contains the value. Previously, every file that imported the component repeated the failure. The failure now shows the line and column of the value instead of a byte range. When the value has the general `StyleResult` type, such as a component prop that receives the styles of its caller, the message suggests typing the prop as `StyleProps` and passing `style.forward(prop)`.

- Updated dependencies:
  - @stillwind/config@0.15.2
  - @stillwind/host@0.15.2
  - @stillwind/native@0.15.2
  - stillwind@0.15.2

## 0.15.1

### Patch Changes

- `stillwind lint` and `stillwind fmt` finish sooner, especially in projects with many source files. The analysis reuses import resolutions, type-checker results, and editor previews between the files of one run, and renders previews only for requests that show them. Loading a CSS graph with `@plugin` statements or a Tailwind CSS configuration is also faster, which shortens builds, development server startup, and the first editor analysis. Diagnostics, fixes, and formatting output are unchanged.

- Updated dependencies:
  - @stillwind/config@0.15.1
  - @stillwind/host@0.15.1
  - @stillwind/native@0.15.1
  - stillwind@0.15.1

## 0.15.0

### Minor Changes

- Vite builds now emit Stillwind stylesheets only from the client environment, which plans them for the whole application, including the producers that server environments render, so server-rendered pages and client chunks load the same stylesheets instead of two versions of them. Server code can import the final manifest from `virtual:stillwind/manifest` and declare its type with `/// <reference types="@stillwind/integration/manifest" />`. This works when the framework builds the server first, as SvelteKit and Astro do, and all environments build in one process. A server producer that the build finds only after the client has planned the stylesheets has no styles, and the build warns about it. `stillwind-manifest.json` now uses version 2, whose `modules` keys are source paths relative to the project root without bundler queries, so `stylesheetLinks` from `stillwind/css` selects a file and all of its query copies by its path.

- With `emission: "split"`, styles no longer depend on the order in which the framework links the split stylesheets. This also holds for server-rendered HTML before JavaScript runs. Each stylesheet places its rules in its own sublayers of the cascade layer that contains `@stillwind-slot utilities;`, grouped by importance and specificity, and the first shared stylesheet declares the order of the sublayers. A more specific rule, such as a `hover:` variant, still wins over a less specific rule from a later stylesheet. Development output uses the same sublayers.

  Split emission now requires `@stillwind-slot utilities;` inside a named cascade layer, as the `stillwind` stylesheet places it in `utilities`. Otherwise the build fails with SW14009. A layer that the stylesheet declares inside that layer fails the build with SW14010. Rules that other stylesheets write directly in the same layer now win over every split stylesheet, so give Stillwind a layer that no other stylesheet writes to.

### Patch Changes

- With `emission: "split"`, the browser no longer loads a split stylesheet twice when the framework has already added a link for it. This affects SvelteKit, Nuxt, TanStack Start, React Router, and SolidStart. Stillwind now uses the framework's link and moves it into the cascade order of `stillwind-manifest.json`. A route stylesheet that the framework adds after the shared stylesheets, during the first load or during client navigation, also takes its manifest position.

- With `emission: "split"`, a production build now emits fewer stylesheets, so a page needs fewer requests. The build joins the utility rules of producers that the same client entries load into one stylesheet, and joins the shared support before and after the utilities, such as the `@layer properties` block, into the first shared stylesheet. Rules of a producer that only server code imports keep their own stylesheet. A server-rendered page that needs one producer of a joined stylesheet also loads the utility rules of the other producers in it. Development keeps one stylesheet for each occurrence.

- With `emission: "split"`, Astro pages now link only the stylesheets of the producers that their route imports, instead of every stylesheet of the build. The selection includes modules that a page imports dynamically, such as content collection entries that `render()` loads. The links also include the styles of the page's `client:only` components and the modules that they import, so these components no longer render without styles until their stylesheets load. A page that `Astro.rewrite()` renders now receives the styles of the rewritten route once, instead of also receiving the styles of the original route. Pages that other integrations inject still receive every stylesheet. In TanStack Start, a route component that route code splitting moves to a separate chunk now generates the same class names on the server and the client, and its rules load with that chunk instead of with the entry on every route. SolidStart route copies that select exports with `?pick=` and Nuxt page copies with `?macro=true` also generate the class names of their file, and the keys of `stillwind-manifest.json` name SolidStart routes by their source path without the query.

- Vite builds with many query-suffixed modules are faster. Modules such as the route chunks that TanStack Router creates with `?tsr-split=` no longer make the TypeScript checker rebuild its program once for each module. Producers that wait for compilation in the same environment now enter the checker together. In a build of tanstack.com, the checker rebuilt its program 9 times instead of 217 times, and the build took 127 seconds instead of 714 seconds.

- Updated dependencies:
  - @stillwind/config@0.15.0
  - @stillwind/host@0.15.0
  - @stillwind/native@0.15.0
  - stillwind@0.15.0

## 0.14.0

### Patch Changes

- `StillwindPlugin` from `@stillwind/integration/rspack` now works with Rspack 2.3.4 and later. These Rspack versions failed the build with a `compilation.rebuildModule()` error when the plugin wrote document CSS.

- Updated dependencies:
  - @stillwind/config@0.14.0
  - @stillwind/host@0.14.0
  - @stillwind/native@0.14.0
  - stillwind@0.14.0

## 0.13.0

### Patch Changes

- The Vite integration no longer stops a build when an import that Stillwind reads for type facts does not resolve. For example, a Svelte component with `import type { HTMLAttributes } from "svelte/elements"` now builds without an alias, although `svelte/elements` exports that path only under the `types` condition.

- Vite development servers now load fonts, images, and other files that the stylesheet references from a directory whose name contains `@`, `+`, or `:`, such as a scoped package like `@fontsource-variable/geist`. Before this fix, the development CSS referred to these files by URLs that Vite did not serve, so the page received an HTML response instead of the file. Production builds were not affected.

- Updated dependencies:
  - @stillwind/config@0.13.0
  - @stillwind/host@0.13.0
  - @stillwind/native@0.13.0
  - stillwind@0.13.0

## 0.12.0

### Patch Changes

- Make CLI and build output easier to read. `stillwind --help` now highlights headings and options, lists `--format files` only for `stillwind fmt`, and suggests valid commands and `--help` for an unknown command or option. Text output colors file paths, codes, `note:`, `help:`, and `docs:` labels, shows `[project N]` only when results come from several projects, and gives `stillwind inspect` diagnostics the same colors and docs links. Compiler and lint messages no longer show internal byte offsets or debug values, name the conflicting framework and source format for `SW02001`, show the rejected prefix for `SW01001`, and use consistent punctuation and backticks. Unterminated blocks, nesting overflows, and syntax errors in CSS now point at the failing character instead of the whole stylesheet. When the failing CSS has no document URI, such as CSS that a plugin generates, the error message names that source and the byte offset. Vite reports compile errors in the error overlay with a clickable location and a code frame, and build warnings use the `stillwind: <rule>: <message> (<path>:<line>:<column>)` form.

- Updated dependencies:
  - @stillwind/config@0.12.0
  - @stillwind/host@0.12.0
  - @stillwind/native@0.12.0
  - stillwind@0.12.0

## 0.11.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.11.0
  - @stillwind/host@0.11.0
  - @stillwind/native@0.11.0
  - stillwind@0.11.0

## 0.10.1

### Patch Changes

- Vite development servers now apply edits of style modules that an editor or tool saves by truncating the file and then writing it. Before this fix, a hot update on Linux could read the file while it was empty, and the edited styles stayed missing until the next edit.

- Vite development servers now reload CSS for every file that is added to a directory that a CSS plugin lists, such as an icon directory. Before this fix, a file that was created while the server started or while the design system reloaded could be missed until the next change in that directory.

- Updated dependencies:
  - @stillwind/config@0.10.1
  - @stillwind/host@0.10.1
  - @stillwind/native@0.10.1
  - stillwind@0.10.1

## 0.10.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.10.0
  - @stillwind/host@0.10.0
  - @stillwind/native@0.10.0
  - stillwind@0.10.0

## 0.9.0

### Patch Changes

- Build Vite applications faster when pages reach source files only through dynamic imports, such as an `index.html` entry with lazy routes or Astro pages. A build now loads the source files that the project's `files` globs select into the type checker before the first compilation, so the checker no longer rebuilds its project for each newly found page.

- Start Vite development servers and apply edits of shared style modules faster. A development server now plans the document stylesheet once after a burst of compilations instead of after each compilation.

- Apply edits of a shared module faster in the Vite development server. A module that imports the edited module receives a hot update only when its transformed JavaScript changes.

- Apply edits of a shared module faster in the Vite development server. When an edit keeps the class names and types that a module exports, for example when it only changes utilities, the modules that import it are not compiled again. Their checker diagnostics then update when they are compiled for another reason.

- Start Vite development servers and apply edits faster in projects whose modules share styles. The development server now prepares the files that the build inputs reach once, and compilations share their scans and checker results until a file changes.

- Load the first page of a Vite development server faster. The server now starts the type checker when it starts, instead of at the first request that compiles a module.

- Update document CSS faster after an edit in Next and Turbopack development. Document CSS reconstruction now reuses the imports of modules whose source is unchanged and reads each level of the module graph concurrently, and Next route discovery reads route directories concurrently. Adding or removing a file still makes reconstruction resolve every import again.

- Start Vite development servers faster in large projects. While no browser is connected, compilations no longer plan the document stylesheet every 200 milliseconds, so the first server-rendered page of a cold start is ready sooner.

- Fix document CSS in large Next applications that use webpack. After an edit, the stylesheet failed with "Maximum call stack size exceeded" while its source map was read, so the page returned an error and the edit never applied.

- Keep Next.js development CSS in sync when routes are added or removed during stylesheet compilation.

- `minifyCss()` now makes more rewrites that keep the meaning of the CSS:

  - A numeric `calc()` in a custom property value or another unparsed value becomes a literal, as in `--x:calc(95 * 1%)` to `--x:95%` and `--y:calc(10px / 4)` to `--y:2.5px`. A division stays when its result does not terminate, such as `calc(1px / 3)`, and a unitless result stays when it is not an integer, unless `@property` registers the custom property as a `<number>`. A negative result also folds, so a property such as `width` that clamps a negative `calc()` result to zero rejects the folded literal instead.
  - Media features use their boolean form when it matches the same devices, as in `(hover:hover)` to `(hover)`.
  - A lower and an upper range of one feature become one interval, as in `(width>=40rem) and (width<60rem)` to `(40rem<=width<60rem)`. Browser targets without range syntax still receive `min-` and `max-` features.
  - `@supports` declarations lose whitespace next to commas.
  - A repeated selector in a selector list is removed, as in `.a,.b,.a` to `.a,.b`.
  - Keyframes that have equal declarations are merged, as in `0%{opacity:0}50%{opacity:0}` to `0%,50%{opacity:0}`.

- Update document CSS faster after an edit in Next and Turbopack development. When an edited module keeps its exports, the modules that import it are no longer compiled again, and their checker diagnostics are refreshed when they are compiled for another reason. Next with webpack also renders the document stylesheet once for each change instead of once for each compiler and layer.

- Build and edit Next applications faster. The Stillwind loaders for Turbopack and webpack in Next now reuse the evaluated configuration, the design system, and the type checker across modules in one process while the configuration and CSS files stay unchanged. Document CSS is compiled again only for the modules whose sources or imported modules changed since the previous reconstruction in the same process.

- Each published npm package and the VS Code extension now include `CHANGELOG.md`, so you can read the release notes of the installed version in `node_modules` or on the extension page.

- Start the React Router development server faster. Stillwind no longer compiles routes in the child compiler that React Router uses to read route exports during development, as it already did in builds.

- Vite builds and development servers now run TypeScript type collection once for all environments, such as client and SSR, while the environments resolve imports of source files to the same files. This shortens builds and the first page load. Packages may resolve differently, for example when SSR externalizes them. An environment that resolves an import of a source file differently continues with its own type collection.

  Hosts that share a `CompilationProject` can set `resolverDomain` on `CompilerHost` to name their resolver. When another domain resolves an import of a source file differently, preparation and compilation reject with `ResolutionMismatchError`. Prepared import links no longer point the checker at package runtime files, so the checker resolves package types itself.

- Production Vite builds compile faster. Compilations in one build now share scanned sources, import resolutions, and type facts, and React Router builds no longer compile styles for route-export scans and client route stubs.

- Build Next applications with Turbopack faster. A production build now loads the entries and the source files that the project's `files` globs select into one type checker that the loader and document CSS compilers of a worker process share, so the checker no longer rebuilds its project for each compiled module.

- Apply edits faster in Next development servers that use Turbopack. The Stillwind loaders of a worker process now keep the project files in one type checker between compilations and watch the application directory for changes, so an edit no longer reloads the whole project into the checker.

- Compile modules faster when they import other style modules. A compilation no longer builds output again for imported modules that did not change.

- Build Vue, Svelte, and Astro projects faster. A module that several entries import is no longer compiled again for each entry while its source and the facts that it reads stay unchanged, and component files now receive the same stylesheet imports as a dependency and as an entry.

- Compile faster when many modules import the same styles. A compilation no longer rebuilds the dependencies whose source did not change, and development servers no longer render the whole stylesheet again when a compilation leaves its producers unchanged. Editing a shared style module in a Vite development server now applies the change sooner.

- `minifyCss()` now removes whitespace next to commas in values that Lightning CSS does not parse, such as custom property values and values that contain `var()`. Inside such a `calc()` or other math function, it also removes whitespace next to `*` and `/`. For example, `calc(var(--spacing) * 4)` becomes `calc(var(--spacing)*4)`, so minified CSS is smaller.

- Build webpack and Rspack applications faster with `StillwindPlugin`. The producer loaders of a compiler now share one design system, compiler session, and type checker while the configuration and CSS files stay unchanged, and document CSS reconstruction reuses their compiled modules instead of compiling every producer again. In watch mode, the shared checker receives the files that webpack or Rspack reports as changed before each compilation.

- Updated dependencies:
  - @stillwind/config@0.9.0
  - @stillwind/host@0.9.0
  - @stillwind/native@0.9.0
  - stillwind@0.9.0

## 0.8.0

### Patch Changes

- A React Router production build no longer fails at random with `Server-only module referenced by client` for a route that imports a `.server` module with `?stillwind.css`, or whose styles depend on a `.server` module. Rolldown could pass the option that Stillwind uses to skip React Router's check to a different resolution that runs at the same time. Stillwind now resolves such an import again when React Router reports this error. Imports that remain in client code are still checked.

- Updated dependencies:
  - @stillwind/config@0.8.0
  - @stillwind/host@0.8.0
  - @stillwind/native@0.8.0
  - stillwind@0.8.0

## 0.7.0

### Patch Changes

- Astro sites that use the ClientRouter now keep Stillwind styles from client scripts after a client-side navigation. Previously, the stylesheet that a client script loaded was removed from the page head when the router swapped pages, so elements that the script created stayed unstyled until a full reload.

- Rules that a Tailwind CSS JavaScript plugin nests inside `@scope` within a selector, such as `@scope (&)`, now stay inside the `@scope` block, as the same rules in a CSS `@utility` do. Previously, each nested selector moved into the `@scope` prelude, so a selector that used `:scope` matched the document root instead of the scoping root and the rule never applied. For example, daisyUI's `join` lost the radius of its outer corners.

  A plugin that passes `addUtilities()` or `addComponents()` an `@scope` rule outside any selector, such as `{ "@scope (.theme)": { ".item": { … } } }`, now fails with an error. Previously, Stillwind generated CSS that styled other elements than Tailwind CSS does, without a diagnostic.

- A SvelteKit server that uses `@stillwind/integration/sveltekit/handle` now starts when the package is installed from npm. Previously, the SSR build left the handle as an external import, so a production server, for example one built with `@sveltejs/adapter-node`, failed to start with `Cannot find package '$app'`. You can remove an `ssr.noExternal` entry that you added for `@stillwind/integration` as a workaround.

- Astro components whose frontmatter ends with a `//` line comment now pass `stillwind lint` and the build. Previously, such components failed with SW31005 ("Astro frontmatter coordinates do not match source"), so a trailing comment such as `// TODO` or a tool directive could fail the whole site build.

- The npm package page now shows that each package includes TypeScript declarations. Packages without a root JavaScript entry declare an empty root module, so TypeScript setups that ignore `exports` report a missing export instead of resolving unrelated types.

- Updated dependencies:
  - @stillwind/config@0.7.0
  - @stillwind/host@0.7.0
  - @stillwind/native@0.7.0
  - stillwind@0.7.0

## 0.6.0

### Patch Changes

- Vite-based integrations, including Astro, now warn when application code or a framework option such as Starlight's `customCss` imports the CSS entrypoint selected in `stillwind.config.ts`. The integration already delivers the compiled CSS, and importing the entrypoint also sends its uncompiled `@theme` and `@utility` rules to the page. Remove the import to fix the warning.

- In development, pages that link `/__stillwind/style.css?environment=ssr` now reload that stylesheet when the CSS changes. Theme edits now reach pages that never load the Stillwind client runtime, such as resumable Qwik pages, without importing the CSS entrypoint or reloading the page.

- The packages now have npm keywords, so the npm search, the Astro integrations library, and other directories that read `keywords` can find them by the frameworks, build tools, and editors that they support. Each package description now states what the package does and which tools it supports.

- Updated dependencies:
  - @stillwind/config@0.6.0
  - @stillwind/host@0.6.0
  - @stillwind/native@0.6.0
  - stillwind@0.6.0

## 0.5.0

### Patch Changes

- During Vite development, server rendering now shows a component edit even when a framework transforms the edited file for the server before the hot update runs. Previously, TanStack Start could keep rendering the component from before the edit until the server restarted.

- Updated dependencies:
  - @stillwind/config@0.5.0
  - @stillwind/host@0.5.0
  - @stillwind/native@0.5.0
  - stillwind@0.5.0

## 0.4.1

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.4.1
  - @stillwind/host@0.4.1
  - @stillwind/native@0.4.1
  - stillwind@0.4.1

## 0.4.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.4.0
  - @stillwind/host@0.4.0
  - @stillwind/native@0.4.0
  - stillwind@0.4.0

## 0.3.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.3.0
  - @stillwind/host@0.3.0
  - @stillwind/native@0.3.0
  - stillwind@0.3.0

## 0.2.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.2.0
  - @stillwind/host@0.2.0
  - @stillwind/native@0.2.0
  - stillwind@0.2.0

## 0.1.0

### Patch Changes

- Updated dependencies:
  - @stillwind/config@0.1.0
  - @stillwind/host@0.1.0
  - @stillwind/native@0.1.0
  - stillwind@0.1.0
