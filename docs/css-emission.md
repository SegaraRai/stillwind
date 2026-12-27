# CSS emission

The applied cascade and the preserved notices are the contract. Other CSS bytes,
CSSOM rule indices, and the physical order of independent declarations are not
public API. All transports preserve the cascade of the
[reference order](css-ordering.md).

## Notices

A notice is a `/*! ... */` comment that the output keeps, such as a license.
A nonempty published stylesheet starts with the Stillwind notice and the Tailwind
notice. The notices that the output requires follow in lexical order, one per
line. Each notice appears once per stylesheet and keeps its original text.
The string that `style.css()` returns is not a published stylesheet, so the
compiler adds no notices to it.

Plugins and authored CSS declare a notice with:

```css
@stillwind-banner {
  /*! Example Icons | Example Author | MIT | https://example.com/license */
}
```

The block must contain exactly one `/*! ... */` comment and optional whitespace.
Any other content fails compilation. The definition that contains the block
decides when the output requires the notice:

- Outside definitions, every nonempty stylesheet requires it.
- Inside `@utility`, output that contains CSS of that utility requires it,
  including CSS that `@apply` adds.
- Inside `@theme`, output that uses a value of that block requires it, including
  values that `@theme inline` substitutes.

Native stylesheet plans keep the CSS body and its `banners` separate. Each part
also carries the notices that its own body requires. A host adds the notices when
it publishes a body, so its source map must skip the added lines and its content
hash must cover them.

Explicit module values expose bodies and notices in `parts`. `cssText(parts)`
from `stillwind/css` combines the bodies and adds each notice once.
`styleSheets` adds the notices of each part to its sheet.

The Tailwind notice is generated from the installed `tailwindcss` package. Run
`vp run @stillwind-internal/tools-tailwind#generate:tailwind-banner` after
updating it. `check:generated:tailwind-banner` reports a stale notice without
writing files.

## Compilation and linking

Compilation produces ordered rule occurrences, their support requirements,
resource references, and dependencies on other producers. These dependencies
come from [style composition](macro-contract.md#style-composition).
A content fingerprint identifies shareable bytes. Repeated rules retain their
positions: removing a red rule repeated after a competing blue rule can change
the winning color.

`planStylesheet` includes the selected producers and their transitive dependencies,
rejects missing or stale artifacts, and expands the authored output template.
Observed selections support incremental development. A complete selection must
identify its target and graph revision; the host is responsible for discovering
the complete graph, including lazy modules and cached transforms.

Complete plans optimize generated declarations. Scheduling uses Webref property
interference, including shorthand/longhand and logical/physical relationships.
Fallback declarations retain their relative order. Plain class rules with equal
bodies can share selector lists across intervening independent declarations.
Unsupported selectors, unknown properties, unknown at-rules and conditional
boundaries conservatively prevent movement. In particular, different pseudo
classes do not establish mutual exclusion.

Production Vite output also minifies CSS syntax and whitespace unless
`build.cssMinify` is `false`. Source maps compose through URL rewriting and
minification. Split builds pack adjacent rules with the same producer ownership
into partitions, retaining their original relative positions.

The plan includes a complete `css` string and ordered `parts`. Each
part carries its content key, template slot, occurrence sequence and producer
ownership. Parts carry complete enclosing conditions and named layers. Anonymous
layers and opaque constructs remain atomic. Parts may repeat the same payload
at different positions. Concatenating parts preserves the reference cascade;
its bytes need not equal the optimized complete string.

A stylesheet containing `@namespace` stays in one fragment, preserving its
[stylesheet-local namespace scope](https://www.w3.org/TR/css-namespaces-3/#scope).

## Development

Vite compiles producer updates serially and publishes versioned plans. The client
tracks active producers and their dependencies, and updates one retained
style element in place. Pruned producers stop contributing rules. Module additions,
deletions and dependency changes update the plan without a CSS-specific
full reload. CSS definition edits with unchanged JavaScript do not invalidate
producer JavaScript. Changes to generated JavaScript still use the framework's
normal HMR behavior, which can require a reload.

Native multi-module compilation publishes artifacts only when the entire
transaction succeeds. A failed watch reload retains the previous CSS for display.
Planning rejects retained artifacts that no longer match their analyses.
Definition reload reprocesses retained analyses. Module updates reuse artifacts
whose complete analysis keys have not changed.

Development compilations record the location of each `style()` call and recipe value
as `module:line:column`. The module is the compiler module identity before its first
`?`, and the line and the UTF-16 column count from 1. `sourceLocations.property`
names a custom property that the compiler declares first in each style rule of the
call that directly contains a declaration. The compiler declares it after prefix
substitution, so the prefixes do not rewrite the name or the path. Definition and
keyframes contributions receive no declaration. The properties slot registers the
property with `syntax: "*"` and `inherits: false` when the CSS declares it, unless the
design system registers the same name. A stylesheet without a properties slot omits
the registration instead of failing. `sourceLocations.attribute` names an attribute
that the compiler adds to the props of a `style()` call by spreading the props into a
new object. Recipe values receive no attribute, and composition bases contribute only
their class, so a composed result carries only the location of its own call. Release
compilations ignore both names.

## Application builds and SSR

Vite defaults to `emission: "single"`. After graph discovery, the linker emits
one stylesheet for automatic producers and their dependencies. Manual CSS-value
producers do not implicitly contribute document CSS. Transform metadata permits
graph reconstruction, and source modules are revalidated on cached builds.

`emission: "split"` emits reusable CSS fragments and
`stillwind-manifest.json`. The manifest lists occurrences in cascade order and
maps producer identities to the occurrences they need, including common support.
Browser loading inserts links at their manifest positions. When the framework
has already added a link with the URL of an occurrence, the loader uses that link
and moves it to the manifest position instead of adding a second link. Network
completion order does not determine final cascade order. Server HTML keeps the
framework's link order until the loader runs. Occurrences with equal content
outside the utilities layer can share one file.

The cascade of the utilities layer does not depend on the order of the links.
The utilities layer is the named cascade layer that encloses
`@stillwind-slot utilities;`. Split emission moves every rule of that layer into
sublayers. Layer order takes precedence over specificity, so the layer first has
one bucket for each importance and specificity of its declarations, such as
`n0-1-0` for normal declarations with one class or `i0-2-0` for important
declarations with two. Each bucket has one sublayer for each occurrence that has
declarations of that kind. A rule whose declarations have several keys, such as a
selector list with branches of different specificities or a rule with important
declarations, is split into one copy for each key. The first occurrence with rules
in the layer is common support and starts with one `@layer` statement. The
statement orders the normal buckets from the lowest to the highest specificity and
the important buckets from the highest to the lowest. It orders the occurrences in
each normal bucket in manifest order and the occurrences in each important bucket
in reverse. A more specific declaration then wins over a less specific one, and a
later occurrence wins between equal specificities, as in one stylesheet. Each
chunk lists the common occurrences before its own, so a host that renders the
links of each chunk in that order places the statement before every occurrence
that uses the sublayers. A sublayer name comes from the content of its
occurrence, so the file of an occurrence changes only when its content changes.
Development output uses the same sublayers.

Because the statement fixes the cascade of the sublayers, a production build packs
occurrences into fewer stylesheets. The manifest lists the occurrences outside the
sublayers first, in cascade order, and joins adjacent ones that the same producers
need, such as the common support before and after the utilities. The occurrences
in sublayers follow. The build joins those that the same client entries load into
one occurrence: the static entries that load an occurrence when one of them loads,
or otherwise the dynamically imported modules that load it. An occurrence that no
client entry loads, such as one of a producer that only server code imports, keeps
its own stylesheet. A page that needs one member of a joined occurrence loads the
whole occurrence, so it can load utility rules that it does not use, for example
when server code renders a component of an island without the island. Development
output keeps one stylesheet for each occurrence.

A split build fails with `SW14009` when a utilities slot is not inside a named
cascade layer, or when repeated utilities slots are inside different layers. It
fails with `SW14010` when the stylesheet declares a layer inside the utilities
layer. Rules that other stylesheets write directly
in the utilities layer win over every occurrence, because they form the implicit
last sublayer. Give Stillwind a layer that no other stylesheet writes to. The
cascade compares `@scope` proximity after layer order, so scoped rules with equal
specificity in two occurrences follow manifest order instead of proximity.

Some frameworks load the unchanged text of a source file under a query and move
code between the file and its copies in later transforms: TanStack Router
(`tsr-split`, `tsr-shared`), React Router (`route-chunk`), SolidStart (`pick`),
and Nuxt (`macro`). Stillwind compiles such a copy under the file's identity, so
the file and its copies generate the same class names and share one manifest key.
A query that also has another parameter, such as Vue's `type`, keeps its own
identity. After all transforms, a module whose code contains none of its class
names loses its automatic producer import, and the chunk of the copy that keeps
the class names receives the rules.

The client environment plans and emits the stylesheets of the whole
application, and only its output contains `stillwind-manifest.json`. Server
environments emit no style rules. A server chunk that contains producers lists an
empty marker stylesheet in its Vite metadata, because SvelteKit loads the client
stylesheets of a page eagerly only when the server chunk of the page also lists
CSS. Astro disables the marker, because it links the CSS of server chunks itself.
Server environments record their producers in a state that
the environments of one build share in the process, so the client plan covers
the server producers that have been recorded when the client build renders.
Frameworks that build the server first, such as SvelteKit and Astro, therefore
get the styles of server-only producers. When a server environment finds a
producer after the client plan, the build warns, and that producer has no
styles. Import such a producer from client code or through its `?stillwind.css`
projection.

Server code reads the final manifest from `virtual:stillwind/manifest`, whose
types `/// <reference types="@stillwind/integration/manifest" />` declares. A
server environment that renders while the client build runs waits for the
manifest. A server environment that renders before the client build starts
embeds a placeholder, and the client build replaces it in the written server
files. All environments must therefore build in one process. The module exports
`undefined` in development, in builds without document styles, and in server
output whose process did not build the client.

Manifest version 2 keys each producer by its source path relative to the project
root, without bundler queries, so copies of one file under different queries
share one key. `stylesheetLinks(manifest, modules)` from `stillwind/css` returns
ordered `{id, href, order}` descriptors. Render their links in that order and
include `data-stillwind-part` and `data-stillwind-order` when the client will
extend the selection. `loadStyles(manifest, modules, document)` installs missing
links in order and resolves when they have loaded. A `href` is the public base
followed by the emitted file name. With a relative base, such as `./`, it is
relative to the client output directory. Client and server must use the same
identifier configuration.

Webpack and Rspack link their completed compilation graph before rebuilding the
shared CSS module. Their ordinary CSS extraction and HMR integrations consume
that module. Loader-only hosts without a complete-graph hook support explicit
CSS values; automatic document emission reports an integration error.

Independent builds are separate ordering domains. Combining their CSS, adding
unmanaged stylesheets, or manually rearranging links requires an application
placement policy. Emission does not change the cascade rules of external CSS.

## Web Components and explicit values

See the browser examples for [Lit](../e2e/webcomponents/lit3/src/Probe.ts),
[Solid](../e2e/webcomponents/solid1/src/Probe.tsx),
[Svelte](../e2e/webcomponents/svelte5/src/Probe.svelte),
[Vanilla](../e2e/webcomponents/vanilla/src/Probe.ts) and
[Vue](../e2e/webcomponents/vue3/src/Probe.ce.vue).

```ts
import { styleSheets } from "stillwind/css";
import { css, parts } from "stillwind/module-css";

shadowRoot.adoptedStyleSheets = styleSheets(parts, shadowRoot.ownerDocument);
// Alternatively pass `css` to an API that accepts stylesheet text.
```

The compiler rewrites the module-specific import. Both named exports and the
default `css` export are supported. An explicit import suppresses automatic
document loading for that producer. Its plan contains required producer styles
and common support in template order, including common rules that occur after
utility slots. Common payloads, including preflight, are shared through immutable
JavaScript fragment imports.

For a Web Components library, set `automatic: false` on the Vite or bundler adapter.
This also suppresses document loading from shared style modules that do not import
`stillwind/module-css` themselves. Explicit CSS projections remain opt-in document
dependencies. The default is automatic loading for ordinary application modules.

Vue SFCs that import explicit CSS values reload their component instances during
development template edits so the component's styles receive the updated values.

For a stylesheet of a few utilities without preflight or the project's other rules,
`style.css()` returns the string directly; see
[Stylesheets](macro-contract.md#stylesheets).

`styleSheets` returns ordered constructed stylesheets without adopting them.
Equal payloads share a sheet within the same Document. Different Documents use
different caches and constructors. Consumers must treat returned sheets as
immutable, since mutation is visible to every shadow root adopting that sheet.
Each shadow root needs its own ordered adoption list.

## CSS values and output slots

The compiler preserves CSS meaning. Whitespace, color abbreviations, and
constant-expression shortening are not public output contracts. The final asset
pipeline owns minification. Compilation preserves lexical boundaries, declaration
order, empty fallbacks, and selector tokens; it does not repair arbitrary generated
strings to match an oracle's spelling.

`@stillwind-slot theme` and `property-initials` insert declarations inside an
authored style rule. `property-initials inherited` and `property-initials non-inherited`
insert only the initial values of registrations with `inherits: true` and
`inherits: false`, respectively, and `property-initials` inserts both. The stylesheet
supplies their selectors. `utilities`, `keyframes`, and `properties` insert rules. A
slot in the wrong syntactic position is skipped, as
[Skipped statements](#skipped-statements) describes. A missing slot for a selected
contribution is an error. Repeated slots repeat their selected contributions at every
position; the application owns the resulting cascade across conditions and layers.

### Shared assets

`@theme asset` declares shared CSS values separately from design tokens:

```css
@theme default asset {
  --image-logo: url("data:image/svg+xml,...");
}

@utility logo {
  mask-image: var(--image-logo);
}
```

The `asset` role is independent of `default`, `inline`, and `static`. Existing
precedence selects both the value and the role of the winning definition. To override
an asset while keeping its role, declare the replacement in another `@theme asset`
block. Namespace resets affect only their block's role: `@theme { --*: initial; }`
keeps assets, and `@theme asset { --*: initial; }` keeps design tokens.

A namespace reset keeps the tokens of the narrower namespaces that
`@stillwind-theme-exclude` names, so `--text-*: initial` keeps `--text-shadow-sm`.
`--name: initial` removes one definition, as in Tailwind: `@theme { --radius-sm: initial; }`
removes `--radius-sm`, so `rounded-sm` no longer resolves. Like a namespace reset, it
affects only its block's role, and an `@theme default` reset keeps an ordinary
definition.

Ordinary assets are selected through `var()` references and transitive dependencies.
They use the same output positions as theme variables, including the `theme` slot.
Each independently rendered stylesheet selects its own dependencies. Variants and
importance apply to consuming rules. Editor previews do not select build output.
Static assets are retained without a reference. Inline assets replace their `var()`
calls with the declared value, including when the call supplies a fallback; strings
and URLs are not searched for references.

Assets are excluded from theme namespaces, `--value()` token selection, `theme()`,
`--theme()`, token restrictions, and checks of theme namespace value types. They remain
available to ordinary CSS variable references. Declaration policies, including length
unit checks through known variables, retain their existing behavior. An asset does
not declare an `@property` registration.

`static` can be combined with `inline`. Utilities then contain the value, and the
stylesheet also declares the token. A `@theme reference` block declares nothing. A
`var()` reference to one of its tokens has the value of the token as fallback, as in
`var(--color-brand, red)`.

The `keyframes` slot receives an `@keyframes` rule of a `@theme` block when an emitted
animation token runs it, or when an `animation` or `animation-name` declaration names it.
`animate-[spin_1s]` and the utilities of `@theme inline` animations therefore keep their
keyframes. Tokens that a selected rule refers to are declared.

## Build-time functions

`--theme()`, `theme()` with a custom property, `--alpha()`, and the scale functions such
as `--spacing()` are replaced during compilation. The position decides what a token
reference becomes:

| Position                                                             | `--theme(--x)` | `theme(--x)` |
| -------------------------------------------------------------------- | -------------- | ------------ |
| Declaration in authored CSS, a definition body, or a `@theme` block  | `var(--x)`     | `var(--x)`   |
| Arbitrary value of a candidate                                       | `var(--x)`     | The value    |
| Condition of `@media`, `@container`, `@custom-media`, or `@supports` | The value      | The value    |

Conditions include those of variant definitions, arbitrary variants, and plugins. A token
of an `@theme inline` block and a reference with the `inline` keyword, such as
`--theme(--x inline)`, become the value in every position. The values of tokens are
resolved once, when the design system loads. When a condition uses a token such as
`--breakpoint-md`, `var()` references in its value to other tokens become their values.
The conditions of an `@import` that stays in the output also receive the values.

An opacity modifier applies to the token and not to the fallback: `--theme(--x / 0.5)`
and `--theme(--x / 50%)` mix 50%. A declaration whose functions have no value is
left out, and so is a rule whose condition has none. The fallback `initial` is written as
is in a declaration, and removes a `@theme` token.

A `color-mix()` of a runtime color in a style rule receives a fallback for older browsers
and moves into an `@supports` rule, in authored CSS and in utilities.

## Skipped statements

Loading leaves out an invalid statement instead of failing, so the rest of the
stylesheet still compiles. The loader records each skipped statement with its location
in the authored source, and stylesheet lint reports the records of the sources that the
host marks for linting:

- `invalid-css-import` reports an `@import` or `@plugin` statement with an invalid
  specifier, options, or modifiers, an import that closes a cycle, and an import that
  the host cannot resolve or read. It also reports an `@import` inside a style rule
  when the imported graph, through imports outside style rules, contains a definition,
  a Tailwind configuration statement, `@stillwind-slot`, a top-level `@variant`, or a
  `@layer` statement. The stylesheet loads without that import.
- `invalid-css-directive` reports a Stillwind directive that the loader skips: a slot
  with an unknown name or in a context that cannot contain its output, a directive in
  the wrong block or statement form, an invalid `@stillwind-dynamic` or
  `@stillwind-css-template`, and an invalid `@stillwind-registry` header or statement.
  It also reports a definition, a Tailwind configuration statement, or a `@layer`
  statement inside a style rule. The loader leaves out the whole statement. `@variant`,
  `@apply`, `@stillwind-slot`, and `@stillwind-require-properties` keep their meanings
  inside a style rule.
- `ignored-definition-condition` reports a definition inside a conditional at-rule,
  such as `@media`. Loading keeps the definition and ignores the condition.

These rules default to `deny`. CSS that the loader cannot divide into statements, such as
an unterminated block, still fails the load. The root stylesheet must be readable.

The bundler integrations run without stylesheet lint. They report every skipped
statement as a bundler warning with the rule name and the source location. The Vite
plugin reports them when it loads or reloads the design system. The webpack, Rspack,
and Turbopack integrations report them when they build the document stylesheet.

Generated keyframes and property requirements travel as metadata with CSS
contributions. Renderers do not reconstruct them from serialized CSS.
`StylesheetRenderer::render_mapped_stylesheet` and `ModuleCssArtifact::mapped`
retain that metadata. Renderers with string inputs accept authored CSS; `module_css` and
`to_css` are inspection outputs rather than reconstruction inputs.

## Authored directives

The compiler expands `@apply` and `@variant` in authored CSS before it resolves theme
references. It finds them in the rule tree of the stylesheet, so text in comments and
strings is never a directive. [Stylesheet lint](standalone-analysis.md#stylesheet-lint)
reads the same tree.

`@apply` replaces the statement with the declarations of its candidates. Whitespace and
comments separate candidates. A candidate that does not resolve contributes nothing:
`.btn { @apply unknown-x; }` becomes `.btn {}`.

Applications keep every selector target and condition of each candidate. Applied
utilities can apply other utilities; a circular application is a compilation error.

A candidate with variants becomes nested rules for those variants, and the selector of
the authored rule is the anchor, as [Variant targets](macro-contract.md#variant-targets)
describes. `.btn { @apply hover:flex; }` becomes
`.btn { &:hover { @media (hover: hover) { display: flex; } } }`. As in Tailwind,
candidates without variants come first in utility order. Candidates with variants
follow in variant order, and candidates with the same variants keep utility order.

`@variant` wraps its block in the rules of each comma-separated variant sequence, and
each sequence receives its own copy of the block. A sequence that does not resolve is
a false condition, so it contributes nothing: `.card { @variant nope { color: red; } }`
becomes `.card {}`, and `@variant nope, print { ... }` keeps only the `print` copy.
The leftmost variant of a sequence is the outermost one, so `@variant dark:hover`
puts the `dark` media query around the `:hover` rule. Nested blocks expand inside the
rules of the enclosing sequences. A `@variant`
statement without a block stays in the output unchanged.

Outside a style rule, a `@variant` block without `@slot` wraps its rules in the same way,
including inside `@layer` and `@media`: `@variant dark { :root { --surface: black; } }`.
A selector variant writes `&` there, which matches the scoping root. A block with `@slot`
defines a variant instead.

`@apply` with only dashed names, such as `@apply --card;` or `@apply --card() --shadow();`,
applies CSS mixins and stays in the output unchanged. `@apply` also works in an `@page` rule.

## Utility bodies

A `@utility` body can contain nested rules, `@apply`, `@keyframes`, and `@property`, as in
Tailwind. Nested selectors can omit `&`: `[data-icon]` means `& [data-icon]`. Bodies
with several selectors keep their declarations and rules in source order. A `!` on the
utility makes all its declarations important, including those that `@apply` adds.

The `(implementation)` header descriptor classifies fixed declarations for lint rules
that expose `checkImplementation`. For example, `@utility icon (implementation) {
width: max-content; height: 1em; }` lets those rules omit its fixed dimensions.
Declarations that consume candidate values through placeholders keep their ordinary
classification. Each definition retains its own classification when several definitions
contribute to the same utility. The descriptor also accepts other header descriptors,
as in `(implementation, tw-sort: width)`, and is available on `@stillwind-utility`.

A custom property can supply values for ordinary properties through the `value-for`
descriptor of `@stillwind-property`:

```css
@stillwind-property --box-size {
  syntax: "*";
  inherits: false;
  value-for: width, height;
}

@utility box-* {
  --box-size: --value([length]);
}
```

`no-arbitrary-colors`, `no-arbitrary-spacing`, and `no-restricted-length-units` check
the value under each listed property. Each property uses its own rule configuration.
Names must identify recognized ordinary properties; duplicates are removed. Invalid
lists are ignored, and the last valid descriptor replaces earlier lists in the block.
The last registration of a custom property supplies its list, including when it omits
`value-for`. Project registrations override package registrations. The compiler removes
the descriptor from emitted `@property` blocks. Declaration restrictions, logical
property checks, value grammar validation, and CSS effects keep the declared property.

Variants select the utility element, and the nested selector of the body applies
inside them. `hover:child` with `@utility child { & > span { color: red; } }` selects
`.x:hover > span`.

`@apply` in a utility body expands after the utility's variants are applied. The
applied declarations therefore stay in the rule of their nested selector and under
the variants of the utility.

`@keyframes` and `@property` rules in a utility body move to the `keyframes` slot when a
used utility contains them, because browsers ignore them inside a style rule. A moved
rule keeps its enclosing at-rules, such as `@media`, and loses its enclosing style rules.
An unused utility contributes no such rules, and equal rules from several rules of a
utility are emitted once.

## Utility definitions with the same name

As in Tailwind, every definition of a utility name contributes: a project `@utility`
adds to the package's utility of the same name instead of replacing it. `@utility
container { padding-inline: 1rem; }` keeps the package's `width` and `max-width`
declarations and adds `padding-inline`. The definitions are evaluated in Tailwind's
registration order, `@stillwind-utility` definitions first, then plugin registrations,
then the stylesheet's `@utility` definitions, and each one that resolves is emitted in
that order, so a later definition wins in the cascade. As in Tailwind, the definitions
that `@plugin` statements generate are plugin registrations wherever the statements
appear, so `@utility probe { color: blue; }` overrides a plugin's `probe` before or
after its `@plugin` statement.
Within the `@stillwind-utility` definitions, and within the stylesheet's `@utility`
definitions, matching definitions are
typed branches of one utility, and a candidate selects the branches that accept its
value. When selected branches write declarations for the same selector, the later
definition wins. Rules with different selectors are emitted in registration order, so
`@utility probe { & > p { margin: 1em; } } @utility probe { & > :first-child { margin: 0; } }`
emits the `:first-child` rule last, and it wins for a first paragraph.

The `(exclusive)` header descriptor makes definitions in one group read a named value
from one source, as one Tailwind functional utility returns the first source that
matches. The first `(exclusive)` definition in registration order whose `--value()`
accepts the value decides the source: a theme namespace, such as `--shadow` for both
`--shadow-*` and `--shadow-*--alt`, or another domain, such as `integer` or `current`.
The other `(exclusive)` definitions apply only when they read the value from that
source, and the choice does not depend on whether the first definition accepts the
modifier. With `--shadow-plain` and `--color-plain` in `@theme`, `shadow-plain` sets
only the shadow. Arbitrary values, variables, and definitions without the descriptor
are not affected. `@utility` and `@stillwind-utility` accept it.

A candidate is static when a definition without `*` has its complete name, including a
leading `-` and the modifier. As in Tailwind, the candidate also remains functional, so
`@utility text-sm { color: red; }` adds to the package's `text-*`. The static and the
functional declarations are ordered like the declarations of two utilities, so the font
size of `text-sm` keeps its place before `leading-6`. `utilityOrder` decides which
declaration of the same property wins:

- `"authored"` compares the source positions of the two definition names. `@utility p-4 {
  padding: 3px; }` after the import of the package overrides the padding of `p-*`, and
  the other declarations of `p-*` still apply.
- `"tailwind"` sorts two rules as Tailwind does: by the properties that they set, and the
  static ones first when the properties are the same. The padding of `p-*` wins.

`overridden-definition` reports a static definition that loses. An
exact definition of the package replaces the package's own wildcard definitions, unless a
theme token has the same name. CSS
escapes in a definition name are decoded, so `@utility tab-1\/2` defines the static
utility `tab-1/2`.

A definition only adds to a utility. `@stillwind-undef-utility` removes definitions, as
[Registry contexts](#registry-contexts) describes.

## Functional utility values

A declaration of a `@utility` body that reads `--modifier()` is left out when the
candidate has no modifier, and the other declarations still apply. A modifier that no
declaration accepts makes the candidate unknown. The whole body, including its nested
rules, decides whether a candidate matches: when the body reads `--value()`, at least one
of these declarations must accept the value, and the others are left out. The package
definitions of one name divide their candidates by the presence of the modifier instead,
and each nested rule must match on its own. When a body reads the modifier only as part
of a fraction or a `ratio`, a candidate with a modifier keeps only the declarations that
use both numbers: with
`@utility box-* { width: --value(integer); aspect-ratio: --value(ratio); }`, `box-4/3`
sets only `aspect-ratio`.

A `@utility` with `*` that reads no value, such as `@utility box-* { color: red; }`,
matches no candidate, because it would accept every value.

`--default(<value>)` in the domain list of `--value()` or `--modifier()` applies when the
candidate has no value or no modifier. `@utility tabs-* { tab-size: --value(integer,
--default(4)); }` also defines `tabs`. A value that matches no other domain does not use
the default.

The wildcard can be escaped, as formatters write it: `--value(--tab-size-\*)`,
`--value([\*])`, and the reset `--tab-size-\*: initial` mean the same as without `\`.

The bare types follow Tailwind. `integer` accepts `0` and larger integers, `number` accepts
nonnegative multiples of 0.25, and `percentage` accepts an integer with `%`. Each has only
its shortest spelling, so `-1`, `+1`, `.5`, `2.50`, and `1e3` do not match. Multiples of the
spacing scale and bare opacity modifiers follow the rule of `number`.

The bare type `ratio` accepts two integers such as `4/3`, which a candidate writes as a
value and a modifier. The hint types include `vector`, `generic-name`, `absolute-size`,
and `relative-size`. `[*]` accepts every value and every type hint.

As in Tailwind, a `@utility` definition of a stylesheet accepts only what it lists. With
`@utility count-* { order: --value([integer]); }`, `count-[1px]` does not match, and
`count-(--x)` needs a hint, as in `count-(integer:--x)`. A namespace such as
`--value(--color-*)` accepts only its tokens, and `[color]` adds arbitrary values. The
`@stillwind-utility` definitions of the package also accept untyped variables and the
arbitrary values of a namespace's types.

A token name can contain an escaped character. `--spacing-1\.5` and `--spacing-1_5` are
the token of `p-1.5`, and `--spacing-1\/2` is the token of `p-1/2`. The package utilities
try such a token before the fraction `1/2`.

## Registry contexts

Each place where utility strings resolve has its own registry of utility, variant, and
arbitrary-property definitions:

| Registry          | Inputs                                                   | Initial definitions       |
| ----------------- | -------------------------------------------------------- | ------------------------- |
| `default`         | `style()`, `style.recipe()`, `style.css()`, and `@apply` | Statements outside blocks |
| `keyframe`        | The frames of `style.keyframes()`                        | Statements outside blocks |
| `view-transition` | `group`, `old`, `new`, and `imagePair`                   | Statements outside blocks |
| `animation`       | The options of a keyframes use, such as `enter("both")`  | None                      |

Statements outside every `@stillwind-registry` block change `default`, `keyframe`, and
`view-transition`. A `@stillwind-registry` block switches the registries that the
statements inside it change, and the registries before the block apply again after it.
A block names one or more registries, separated by commas, and an unknown or missing
name is an error. Blocks may nest, and the innermost block decides. The `animation`
registry changes only through blocks that name it, and it rejects every arbitrary
property until a statement accepts one.

```css
@stillwind-undef-utility shadow-*;

@stillwind-registry animation, view-transition {
  @stillwind-undef-utility duration-*;
  @utility duration-* {
    animation-duration: --value([time]);
  }
}
```

A block contains only these statements, and any other statement is an error:

- `@stillwind-undef-utility <pattern>;` removes the matching utility definitions that
  register before it.
- `@stillwind-undef-variant <pattern>;` removes the matching variant definitions that
  register before it.
- `@stillwind-undef-arbitrary-property <pattern>;` rejects arbitrary-property candidates
  for the matching properties, and `@stillwind-arbitrary-property <pattern>;` accepts
  them again. The last matching statement decides, and a property that no statement
  matches is accepted.
- `@utility`, `@stillwind-utility`, `@custom-variant`, `@variant`, and
  `@stillwind-variant` add definitions in their own layer.
- A nested `@stillwind-registry` block.

Statements register in this order: statements in `@plugin` answers first, then the
other statements, each group in source order. An undefinition therefore removes plugin
definitions wherever the `@plugin` statement stands. A plugin cannot remove
`@stillwind-*` definitions of the package, because its statements register before them.
The definitions that remain resolve in the layer order that
[Utility definitions with the same name](#utility-definitions-with-the-same-name)
describes.

A pattern is `*`, an exact name, or a prefix followed by `*`. `duration-*` matches the
definition `duration-*` and the exact names that start with `duration-`, such as
`duration-initial` and a plugin's `duration-300`. It does not match `-duration-*`,
because a pattern for negative names starts with `-`.

An exact name also removes that name from the earlier wildcard definitions that match it.
After `@stillwind-undef-utility shadow-lg;`, `shadow-*` accepts neither `shadow-lg` nor
`shadow-lg/50`, and it still accepts `shadow-md`. A name with a modifier, such as
`w-1\/2`, removes only the candidate with that modifier.

Compilation does not request a candidate of a dynamic family from the host when a
`default` undefinition matches its name.

The package's blocks make these changes:

- `keyframe` writes the transform, filter, and backdrop-filter families through typed
  `--sw-motion-*` registrations, such as `--sw-motion-translate-y` with
  `syntax: "<length-percentage>"`. A browser interpolates a typed registration between
  frames. The `--tw-*` registrations of element utilities have `syntax: "*"`, so a
  frame that set `--tw-translate-y` would switch the value halfway through the
  animation. `@property` cannot register a shadow list, so `shadow-*` and
  `text-shadow-*` write `box-shadow` and `text-shadow` directly, and a frame cannot
  combine a shadow with a ring. The registry removes shadow colors, `ring`, `ring-*`,
  `inset-shadow-*`, `inset-ring`, `inset-ring-*`, `drop-shadow-*`, and the
  `transition`, `duration`, `ease`, `delay`, and `animate` utilities.
- `animation` defines `duration-*`, `ease-*`, `delay-*`, and the fill-mode,
  direction, play-state, and iteration words as `animation-*` declarations, and it
  accepts `animation-*` arbitrary properties.
- `view-transition` replaces `duration-*`, `ease-*`, and `delay-*` with the
  `animation-*` definitions of `animation` and adds the words. These set the animations
  of the pseudo-elements, and the other utilities style the pseudo-elements.

These blocks precede the stylesheet, so they change only the package's and plugin
definitions. A stylesheet `@utility` with a name that a block replaces also reaches
`keyframe` and `view-transition`. For example, `@utility duration-slow` sets
`transition-duration` in a view transition. The `bypassed-undefinition` lint reports
such a definition. Write it in a `@stillwind-registry default` block to keep it out of
the other registries, or in a block that names those registries to define it there.

## Marker classes

A selector that names another class, such as `.card &` or `[class~="not-prose"] *`,
needs that class on some element as written. A marker class is a class that a
candidate adds to the element as written, beside its generated classes, so separately
compiled `style()` calls agree on the class that such a selector matches.

The design system collects marker classes from two sources:

- `@stillwind-marker name;` declares one. `@stillwind-marker name (modifiable);` also
  accepts a named modifier and adds the class as written, so `group/menu` adds
  `group/menu`. The package declares `group` and `peer` this way.
- Every class that the style rule selectors of a `@utility`, `@custom-variant`, or
  `@variant` definition name is an exact marker. This includes classes inside `:not()`
  and `:has()` and whole class attribute matches such as `[class~="name"]`. A utility's
  own name is a marker when its body writes it, as `:where(.prose > :first-child)` does
  in a `@utility prose`. The body can write `:is(&, .prose)` instead. The utility then
  works without the class, as in `md:prose`, and `invalid-marker-use` does not report it.
  `&` names no class. A partial
  attribute match such as `[class*="name"]` names no class.
- `@stillwind-marker-source "css";` makes the classes that the rules in the string select
  exact markers, as a definition body does. It defines and emits nothing, and directives
  inside the string have no effect.

Definitions from stylesheets, native plugins, and Tailwind plugins contribute in the same
way. `@utility card-title { .card & { color: red; } }` makes `card` a marker, so
`style("card")` adds the class `card`.

A marker name can also be a utility. The candidate then adds the class and contributes the
utility's CSS: with `@utility card { & .card-title { margin: 0; } }`, `style("card")`
adds both `card` and the generated class of `card`.

A marker class is unconditional. A candidate with variants, `!`, a leading `-`, or a
modifier that the marker does not accept adds no class, and neither does a candidate in
`@apply` or in a document-level style. `invalid-marker-use` reports such a candidate.
When a utility of the same name resolves, the candidate still contributes that utility:
`hover:card` applies the `card` utility under `:hover` without the class, as in Tailwind,
and the rule still reports it. `ignoredClasses` lists the marker classes that the rule
does not report.

Editors complete marker class names in ordinary utility inputs whose candidate has no
variants, `!`, or leading `-`. They do not complete them in `@apply` or in document-level
styles. Clients with snippet support also receive `name/` for a modifiable marker. A hover
over a candidate that adds a marker class names the class. It also names the
`@stillwind-marker` statement, the utilities and variants, or the plugin CSS that make
the class a marker.

## Plugins

A plugin is JavaScript that generates Stillwind CSS. A stylesheet loads it with
`@plugin "<name>";`, or with `@plugin "<name>" { option: value; }` to pass options. The
host looks up `<name>` in the `plugins` configuration entry first. Otherwise it imports
the package from the stylesheet and uses its default export. Node hosts use Node
resolution. The browser language server bundles the package from the captured workspace,
as it bundles configurations, so the package must not import Node modules. A
`BrowserProject` without plugin operations accepts only configured plugins.

The options block contains only `name: value;` declarations, and the last semicolon is
optional. The loader rejects other statements, empty values, and values with `{}`
blocks. Comments are not part of a value, and strings keep their quotes, so a `;` inside
a string does not end the declaration.

Node hosts import a package name with Node's module cache, so a changed package takes
effect only in a new process. A relative or absolute path names a local plugin file. Node
hosts bundle that file with its local imports, as they bundle configurations, and register
the bundled files and resolved packages as dependencies of the design system. A change to
a bundled file evaluates the plugin again at the next load. The browser language server
evaluates a package again when the text of any file in its bundle changes.

A plugin reads files through its context: `resolve()` resolves a module request from the
stylesheet with the host's resolution, and `read()` reads a file. Plugins that use these
operations instead of Node APIs also run in browser hosts.

The CSS that the plugin's `css()` returns replaces the statement, at the statement's
position in the graph. That CSS must not contain `@import` or `@plugin`.

A plugin defines a utility family on demand when its CSS contains
`@stillwind-dynamic <prefix>*;`, `@stillwind-dynamic <prefix>[*];`, or both. The first
form accepts named candidates such as `icon-mdi--close`. The second form accepts
bracket candidates such as `icon-[mdi--close]`, whose value is nonempty and contains no
`:`, `[`, `]`, or spaces. When a module uses a candidate of the family that has no
definition, compilation reports the candidate. A module uses the candidates and variants
of its style inputs, such as `style()`, `style.css()`, `style.media()`, keyframes, and
view transitions. Comments and other strings in the module do not count. The host then
passes each reported candidate to the plugin's `resolve()`, adds the returned CSS after
the plugin's CSS, reloads the design system, and compiles the module again, for at most
three rounds. The candidate arrives without variants, modifiers, or `!`. A plugin can
leave a candidate undefined, and the host does not pass that candidate again while the
design system stays loaded. A reload passes the earlier candidates of the same statement
to `resolve()` again, before any module compiles, so the plugin can read changed files.

A family that accepts both forms resolves a bracket candidate like its named spelling:
`icon-[mdi--close]` is `icon-mdi--close`. Compilation reports the named spelling, and
the `prefer-canonical-utilities` lint suggests it in place of the bracket form. A
family that accepts only the bracket form reports the bracket candidate as written, and
the plugin defines it under that name, such as `@utility icon-[mdi--close]`. The named
spelling then stays undefined.

An ordinary `@utility` definition with the same prefix takes a bracket candidate when it
accepts the bracket value by grammar. Then the family does not receive the candidate, and the
lint keeps the bracket spelling. With `@utility icon-* { --size: --value([length]); }`,
`icon-[2rem]` selects that definition, and `icon-[mdi--close]` still belongs to the family.
The fallback that emits an unhinted arbitrary value as written does not apply to a candidate
of the family. Plugin CSS is an internal source, so source maps and diagnostics do not point
into it.

The `catalog()` of a plugin lists the candidates that editors complete for its families.
The host calls it once with an empty input for the candidates that editors always offer.
It calls it again with the utility text before the cursor, without variants, so a large
family can be listed after the input narrows it. The host keeps only names that start
with the input. A name that ends with `-` is incomplete: editors insert it and request
completion again.
[`@stillwind/plugin-iconify`](../plugins/iconify/README.md) is the official plugin.

Tailwind CSS v4 JavaScript plugins use the same `@plugin` statement. The host accepts
a handler function, an object with `handler` and optional `config`, or a factory from
`plugin.withOptions()`. Factory options convert values as Tailwind does: `true`, `false`,
`null`, and numeric text become those values, a quoted string loses its quotes, other text
stays a string, and a comma-separated list becomes an array. Ordinary handlers reject options.

The adapter supports `addBase`, `addUtilities`, `addComponents`, `matchUtilities`,
`matchComponents`, `addVariant`, `matchVariant`, `theme`, `config`, and `prefix`. The
`prefix` function returns its class name unchanged, because Stillwind has no class prefix.
`addVariant` and `matchVariant` skip the v3 `:merge()` form, as Tailwind v4 does.
Dynamic utilities accept named and arbitrary values, type hints, negative values,
fractions, and slash modifiers. Callbacks receive values and modifiers as Tailwind
passes them: arbitrary text decoded as in Tailwind, `(type:--name)` as the type hint
and `var(--name)`, and a value from `values` unchanged, so a number stays a number.
An arbitrary value without a type hint reaches a typed registration only when
Tailwind's type inference assigns it one of the types, which is a separate check from
the CSS validation of Stillwind's own utilities. Color utilities apply opacity
modifiers before calling the handler. A `matchVariant` registration accepts a named
value only when `values` maps it to a string, and the bare root uses `DEFAULT`.
The host loads the adapter, and the `tailwindcss` package that it needs, only when a
statement selects a Tailwind plugin or the project sets `tailwind` or `important`, so
`tailwindcss` is an optional peer dependency of `@stillwind/host`.

Callbacks run in the host, and the compiler receives ordinary `@utility` definitions.
A static utility from `addUtilities` keeps its name. As in Tailwind, each selector
registers every class that it contains outside attribute selectors and outside the
arguments of `:not()`, `:nth-child()`, and `:nth-last-child()`: `.outer .inner`
registers `outer` with `& .inner` and `inner` with `.outer &`. Each registration names
the other class, so both are [marker classes](#marker-classes). A top-level `@keyframes`
or `@property` rule of `addUtilities` is global CSS. Such a rule inside a utility, including
one that a `matchUtilities` callback returns, follows [Utility bodies](#utility-bodies).
An empty at-rule object, such as `"@apply p-4": {}`, becomes the statement `@apply p-4;`.
The CSS that a `matchUtilities` callback returns for one candidate becomes
`@utility <candidate> (functional) { ... }`, which belongs to the functional utility of
its root, so `duration-300` from `tailwindcss-animate` adds `animation-duration` to the
package's `transition-duration`. When the plugin registers a `matchUtilities` or
`matchVariant` callback, the host runs it for each value in `values`, except keys that
start with `__`, and passes the selectors of the generated CSS in `@stillwind-marker-source`
as empty rules. The classes that its selectors name are therefore markers before any candidate
requests a value, so the class that a candidate adds does not depend on which module the host
compiles first. Two more descriptors reproduce Tailwind's exceptions. A registration whose
types include `any` and another type becomes `(functional, fallback)`, which applies only
when no other definition resolves. When a typed callback rejects an arbitrary value because
of an invalid modifier, `(functional, stop)` ends the evaluation of the definitions that
Tailwind registers later. The output of each `@plugin` statement stays at the
statement's position, and [CSS ordering](css-ordering.md#l1---declaration-order-inside-one-rule)
places its utilities before the other utilities. A stylesheet's `@custom-variant`
replaces a plugin's variant of the same name wherever the `@plugin` statement stands,
as in Tailwind.

In the nested selectors of a Tailwind plugin's utility, the utility's own class also stands
for its element. `@tailwindcss/typography` writes `:where(.prose > :first-child)` inside
`.prose`. Tailwind replaces the class there with the class of the candidate, such as
`md:prose`. Stillwind writes `:is(&, .prose)`, so the rule applies under variants, and it
also matches a `prose` inside another `prose` whose generated class differs. In a
`matchUtilities()` callback, the class becomes `&` alone. An outer selector such as
`.foo + .foo`, and rules inside `@scope`, keep the class as written.

Plugin theme configuration supports functions and `extend`, and `theme()` reads the CSS
theme with the same key mapping as Tailwind, such as `colors` to `--color-*` and
`transitionDuration.DEFAULT` to `--default-transition-duration`. Values that the plugins
configure are written back as CSS theme variables. A value that refers to its own
variable, such as daisyUI's `colors.primary: "var(--color-primary)"`, would make that
variable invalid through a cycle, so utilities inline it and no variable is declared.
Ordinary `@theme` values take precedence over them, and they take precedence over
`@theme default` values. Tailwind's v3 default theme answers `theme()` reads without CSS
or plugin values, but it is never written back.

A configured `fontFamily.sans` also sets `--default-font-family`,
`--default-font-feature-settings`, and `--default-font-variation-settings`, which the
preflight uses for documents. A configured `fontFamily.mono` sets the matching
`--default-mono-font-*` variables for code. Settings that a `[family, settings]` tuple
omits become `normal`. These variables are written even without the default theme.
When an ordinary `@theme` value defines `--font-sans` or `--font-mono`, the
corresponding variables are not written, as in Tailwind.

All configurations, including presets and the configurations of nested plugins, merge
in registration order. The project's `tailwind` field takes the place of Tailwind's
`@config` file. The loader removes a stylesheet's `@config` statement, and the
`ignored-tailwind-feature` lint rule reports it. The field accepts a configuration or a
promise for one. Its configuration merges after every plugin configuration, so its keys
replace the same keys of plugin configurations, as in Tailwind. The project's `important`
field sets the `important` key in the same way, and setting it together with
`tailwind.important` is an error.

The theme configuration, `important`, `darkMode`, `theme.container`, and the
registrations of the plugins in the `tailwind` field apply to the whole stylesheet.
The native loader therefore adds a `@plugin` request after the root stylesheet, and the
host answers it with their CSS. `config()` reads Tailwind's resolved configuration: `theme`,
`darkMode`, `prefix`, `blocklist`, and `important`, where the last configuration that
defines a key sets it. Other keys return the fallback, as in Tailwind. Paths use
Tailwind's key syntax, so `config("theme[colors][brand]")` and
`config("theme.colors.brand")` read the same value.

`important: true` makes every declaration of a class utility `!important`, including
the package's utilities. A selector string, such as `important: "#app"`, nests every
class utility rule in a rule with that selector, so `p-4` matches only inside `#app`.
Neither form changes `@apply`, and keyframes stay at the stylesheet root.
The `screens`, `aria`, `data`, and `supports` keys of `theme` define variants, as in
Tailwind. `aria: { polite: 'live="polite"' }` makes `aria-polite` mean
`aria-[live="polite"]`. A string screen, and one with only `min`, becomes a
`--breakpoint-*` variable. A screen with `max` or `raw`, and a list of screens, become a
variant with a media query. A new name follows the breakpoints in the variant order, the
name of a built-in variant such as `portrait` replaces it at its position, and an ordinary
`--breakpoint-*` token of the same name wins. When `screens` replaces the default theme,
the variants of the default breakpoints, such as `md`, remain, but `min-md` and `max-md`
do not. `theme.container` adds a `container` definition after the package's one, as
Tailwind does: `center` adds `margin-inline: auto`, `padding` adds `padding-inline` for
the default and for each breakpoint, and `screens` replaces the maximum widths.

`darkMode` redefines the `dark` variant with Tailwind's mapping. `"selector"` becomes
`&:where(.dark, .dark *)`, `"class"` becomes `&:is(.dark *)`, and a `[mode, selector]`
tuple replaces `.dark`. `"media"` uses `prefers-color-scheme`, and
`["variant", selectors]` uses the selectors, each of which must contain `&`. As in
Tailwind, this variant replaces a plugin's `dark` variant, and a stylesheet's
`@custom-variant dark` replaces it.

`config()` returns `prefix` and `blocklist`, but these keys do not change the output.
Generated class names are unique without `prefix`, and the project's `themePrefix` field
prefixes theme variables. Blocked candidates still generate CSS. The
`no-restricted-utilities` lint rule replaces `blocklist`.

Editor catalogs list finite candidates without running their callbacks. Selecting a
completion resolves its CSS without adding that candidate to the application's used CSS.
An `@import` of a URL that starts with `https://`, `http://`, `//`, or `data:` is not
loaded. It stays in the output for the browser, before every rule, because browsers ignore
an `@import` after other rules. When the stylesheet names cascade layers before the import,
also inside other layers and conditions, a `@layer` statement before the import keeps
their order. An import in a file that has its own conditions, such as
`@import "./fonts.css" layer(base) screen`, moves into a `data:` stylesheet that receives
these conditions. A URL that starts with `//` receives `https:` there, because it cannot be
resolved against a `data:` URL. Such an import inside a block, or in a file that a style
rule imports, cannot apply there, so loading skips it.

CSS distributions load through `@import`. Their `--spacing(<value>)` becomes
`calc(<spacing scale> * <value>)` with the theme's spacing scale, and
`--alpha(<color> / <alpha>)` becomes a `color-mix()` as in Tailwind. The scale function
comes from the registry statement `@stillwind-theme-namespace --spacing-* [length] scale;`,
which makes `--spacing` the scale of the `spacing` namespace. Any stylesheet can declare
another namespace with a scale in the same way. Tailwind multiplies every plain number in
`--alpha()` by 100, so `--alpha(red / 50)` is 5000%, which `color-mix()` rejects; write
`50%` or `0.5`. In `--theme()`, a number above 1 is a percentage, so
`--theme(--color-red-500 / 50)` mixes 50%.

`scale(px: 1px)` also declares fixed captures. Both `--value(--spacing())` and
`--value(--spacing-*)` try named tokens before fixed captures and numeric multiples.
Fixed captures do not require an active scale token, so `p-px` resolves after
`--spacing: initial`, as in Tailwind. They participate in completion and canonical
replacements. A later namespace declaration replaces its types and scale.
`@stillwind-theme-exclude --font-* --font-weight-*;` excludes a narrower namespace
from the wider namespace's `--value()` patterns.

A utility without a capture reads the bare token of a namespace. With
`@utility rounded { border-radius: --value(--radius); }`, `rounded` uses `--radius`, and
it does not resolve when `--radius` is not defined. `--value(--backdrop-blur, --blur)`
tries the tokens in order. `--stillwind-builtin-shadow-color(--shadow, …)` reads the
bare `--shadow` token in the same way. Its first argument can also be `[shadow]` for an
arbitrary value. A word before the source changes each shadow of the list: `inset` adds the
keyword, and `drop-shadow` writes each shadow as its own `drop-shadow()`. Without a second
argument, the function keeps the colors.

`--stillwind-builtin-token(--x, <default>)` in a package definition refers to the token, or
writes the default when the token is not defined. Unlike `--theme()`, the reference has no
fallback.

An entry `[*]` in `--modifier-map()` accepts every arbitrary modifier as written. The
`(named)` header descriptor makes a definition reject arbitrary values and variables, and
`(typed)` makes it reject an arbitrary value that matches none of its types.

An exact package definition yields to a theme token that the package's wildcard definitions
read by the same name. With `--radius-full` in `@theme`, `rounded-full` uses the token.

The `integer`, `number`, and `percentage` domains accept an inclusive range after the
name. `--value(percentage [50,200])` accepts `font-stretch-150%` and rejects
`font-stretch-300%`. The range limits the number without its `%`, and `∞` leaves a side
open, as in `integer [1,∞]`. [Functional utility values](#functional-utility-values)
describes the accepted numbers.

`@stillwind-legacy-utility old new;` names a legacy utility that canonical lint rewrites
to its current name. A trailing `*` in both names keeps the rest of the name, so
`start-* inset-s-*` rewrites `start-4` to `inset-s-4`. Lint uses the rewrite only when
the old name does not resolve, or when both names produce the same CSS.
`@stillwind-legacy-theme-key fontSize --text-* extend;` names the theme namespace that
a Tailwind v3 config key reads in `theme()` and in plugin configuration. Without a
statement, the key reads the namespace with its kebab-case name. The optional `extend`
adds the CSS values to the v3 default values that plugins see, and `replace` replaces
them.

Plugin selectors that name other classes, such as the component classes of daisyUI and
the `not-prose` class of `@tailwindcss/typography`, match through
[marker classes](#marker-classes). Browser hosts require plugin packages that can execute
without Node APIs.

The projects in [`e2e/plugins/tailwind`](../e2e/plugins/tailwind/stillwind.config.ts)
exercise installed plugins and CSS packages in Vite development and production builds and
in Rspack production builds. The package's
[comparison cases](../e2e/plugins/tailwind/tests/comparison.test.ts) build every plugin and
CSS package with Tailwind and with Stillwind and compare the computed styles in Chrome.
These checks cover CSS only. They do not run the JavaScript of a package, such as Preline.
Run them with `vp run --filter @stillwind-internal/e2e-tailwind-plugins test:e2e`, or select
`tailwind-plugins` in the E2E matrix.

The projects in [`e2e/plugins/iconify`](../e2e/plugins/iconify/stillwind.config.ts) check
that the package's sizes override icon sizes in development and production. Run them with
`vp run --filter @stillwind-internal/e2e-iconify-plugin test:e2e`, or select `iconify-plugin`
in the E2E matrix.

## Browser targets

Set `target` in `stillwind.config.ts` to minimum browser versions:

```ts
import { defineConfig } from "stillwind/config";

export default defineConfig({
  projects: [
    {
      css: "src/stillwind.css",
      files: ["src/**/*.{ts,tsx}"],
      target: ["chrome111", "firefox113", "safari17"],
    },
  ],
});
```

`target` accepts one string or an array. Browser names are `android`, `chrome`,
`edge`, `firefox`, `ie`, `ios`, `opera`, `safari`, and `samsung`. Versions contain
one to three decimal components, such as `safari16.2`. Omission or an empty array
keeps color compatibility output.

Targets only remove generated color fallbacks and their capability queries.
They do not lower CSS syntax or change authored `@supports` rules. Every target
must support a value before its fallback is removed. `color-mix()` requires
Chrome/Edge/Android 111, Firefox 113, Safari/iOS 16.2, Opera 97, or Samsung 22.
Colors containing `currentcolor` or runtime color variables require Safari/iOS 17,
matching the preset's guard against earlier WebKit failures.

Without removal, color compatibility output follows Tailwind: known theme values
can supply an sRGB fallback, unresolved variables and `currentcolor` keep the
first color without its opacity, and fixed arbitrary colors need no extra branch.
Final asset minification can evaluate a fixed fallback for older browsers.

## Tailwind comparison

`tools/tailwind-compat/comparison.ts` compares CSS under an explicit shared
environment. It reserves `properties, theme, base, components, utilities` order,
places Tailwind's theme keyframes into Stillwind's theme slot for comparison,
removes `source(none)` when candidates are supplied explicitly, and resolves only
recorded resource placeholders against the fixture's virtual base.
Inside support conditions, equal-valued `background` and `background-image`
tests are equivalent for this comparison; ordinary declarations have no such exception.

The parity check compares the cases that define utilities in both `utilityOrder` modes,
and the other cases in the default mode. It fails for every other difference.
`intended-differences.ts` lists the fixture candidates for which Stillwind generates
different CSS by design, with the reason and the expected Stillwind CSS. The check also
fails when such an output changes or becomes equal to Tailwind's.

The comparison retains layer bodies and conditions, property registrations,
fallbacks, importance, selectors, keyframe contents, and interfering declaration
order. CSS parsing, calc evaluation, and Lightning CSS normalize representation.
Lightning CSS lowers nesting on both sides before minification.
Empty custom-property values remain distinct from missing or invalid values.
These rules define the harness context; they do not prove arbitrary CSS equivalence.
Integration tests separately check real resource owners, URLs, maps, and delivery order.

## Final asset minification

`stillwind-css` provides final asset minification through Lightning CSS with the
`minify` Cargo feature. The operation is independent of compilation and project
selection. Call it after expanding Stillwind directives, selecting the asset's
rules, and resolving resource URLs.

After Lightning CSS optimizes the stylesheet, the operation applies these rewrites.
A rewrite of a common form may change the result in a rare case when the change is
small. A rewrite of a rare form keeps the meaning of the stylesheet for every browser
target. The paragraphs after the table list the cases that can change.

| Rewrite                                                          | Example                                                                      |
| ---------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| Remove whitespace next to commas in unparsed values              | `var(--f,Arial, sans-serif)` to `var(--f,Arial,sans-serif)`                  |
| Remove whitespace next to `*` and `/` in unparsed math functions | `calc(var(--s) * 4)` to `calc(var(--s)*4)`                                   |
| Fold a numeric `calc()` in an unparsed value                     | `--x:calc(95 * 1%)` to `--x:95%`                                             |
| Remove whitespace next to commas in `@supports` declarations     | `(color:color-mix(in lab, red, red))` to `(color:color-mix(in lab,red,red))` |
| Write a media feature in its boolean form                        | `(hover:hover)` to `(hover)`                                                 |
| Merge a lower and an upper range of one feature                  | `(width>=40rem) and (width<60rem)` to `(40rem<=width<60rem)`                 |
| Remove a repeated selector from a selector list                  | `.a,.b,.a` to `.a,.b`                                                        |
| Merge keyframes that have equal declarations                     | `0%{opacity:0}50%{opacity:0}` to `0%,50%{opacity:0}`                         |

Unparsed values are values that Lightning CSS keeps as tokens, such as custom property
values and values that contain `var()`. A `calc()` call folds only when its arguments
are numeric. A division folds only when the divisor is a unitless number and the
quotient is a terminating decimal, so `calc(10px / 4)` becomes `2.5px` but
`calc(1px / 3)` and `calc(10px / 2px)` stay. Browsers without typed arithmetic reject
a division by a dimension, so folding it would make an invalid declaration valid
there. A unitless result must be an integer, because an `<integer>` property rounds
`calc(1.5)` but rejects `1.5`.

These `calc()` folds can change the result in rare cases:

- A negative result folds. A property such as `width` clamps a negative `calc()`
  result to zero but rejects the same negative literal.
- When an operand of a division is not exactly representable in binary, as in
  `calc(.3 / .1)`, the browser's result can differ from the folded literal in the
  last place.
- The value of a custom property that an `@property` rule in the same asset registers
  with `<number>` as its only data type may fold to a fraction, as in `calc(98 / 100)`
  to `.98`, because its computed value is already that number. Browsers without
  `@property` substitute the `calc()` call instead, so an `<integer>` property that
  reads the value rounds it there. Another stylesheet that registers the same name
  with another syntax also invalidates this assumption.

A media feature takes its boolean form only when no other value of the feature is true
in a boolean context, so `(pointer:fine)` stays. Lightning CSS lowers a merged range to
`min-` and `max-` features while printing for browser targets that do not support
range syntax. Keyframes merge only when no offset appears in more than one keyframe of
the rule.

```rust
use stillwind_css::{CssMinifyOptions, minify_css};

let result = minify_css(css, &CssMinifyOptions {
    filename: "app.css".into(),
    source_map: true,
    ..CssMinifyOptions::default()
})?;
```

The Node binding exposes the same service:

```ts
import { minifyCss } from "@stillwind/native";

const result = minifyCss(css, {
  filename: "app.css",
  targets: {
    chrome: 120 << 16,
    safari: (17 << 16) | (2 << 8),
  },
  sourceMap: true,
  inputSourceMap: upstreamMapJson,
});
// result.css, result.sourceMap (JSON string when requested), result.warnings
```

The existing bundler integrations choose their own minification path. Exporting
this function does not automatically apply it to compiler output.

### Options

| Rust field                | JavaScript field        | Default and contract                                              |
| ------------------------- | ----------------------- | ----------------------------------------------------------------- |
| `filename`                | `filename`              | `input.css`; input identity for diagnostics and maps              |
| `targets`                 | `targets`               | Unspecified; browser names mapped to packed versions              |
| `include`                 | `include`               | Empty; features to always transform                               |
| `exclude`                 | `exclude`               | Empty; features to preserve even for older targets                |
| `source_map`              | `sourceMap`             | `false`; return a separate v3 map                                 |
| `input_source_map`        | `inputSourceMap`        | Absent; v3 JSON mapping this exact input CSS to its sources       |
| `include_sources_content` | `includeSourcesContent` | `true`; include source text in the output map                     |
| `unused_symbols`          | `unusedSymbols`         | Empty; names the caller has established are unused                |
| `error_recovery`          | `errorRecovery`         | `false`; allow invalid input to be discarded with parser warnings |

Browser keys are `android`, `chrome`, `edge`, `firefox`, `ie`, `ios_saf`, `opera`,
`safari`, and `samsung`. Versions are `major << 16 | minor << 8 | patch`, with one
byte per component. Configuration lookup and Browserslist resolution belong to the
host. Unknown browser keys and values larger than 24 bits are errors.

Features use Lightning CSS's case-sensitive names: `Nesting`, `NotSelectorList`,
`DirSelector`, `LangSelectorList`, `IsSelector`, `TextDecorationThicknessPercent`,
`MediaIntervalSyntax`, `MediaRangeSyntax`, `CustomMediaQueries`, `ClampFunction`,
`ColorFunction`, `OklabColors`, `LabColors`, `P3Colors`, `HexAlphaColors`,
`SpaceSeparatedColorNotation`, `FontFamilySystemUi`, `DoublePositionGradients`,
`VendorPrefixes`, `LogicalProperties`, and `LightDark`. The groups `Selectors`,
`MediaQueries`, and `Colors` are also accepted. Unknown names and overlapping
include/exclude flags are errors, including overlap through group flags.

### Source maps and errors

An input map requires output mapping to be enabled. Ordinary v3 maps are accepted;
indexed maps are rejected. Input map `sourceRoot` is retained on the composed map.
Embedded `sourceMappingURL` comments are ignored. The host publishes the returned
map and attaches its URL to the CSS if needed. Neither CSS imports nor map URLs
are fetched by this API.

Mapping granularity, coordinate behavior, and the other CSS optimizations follow
Lightning CSS and Parcel Source Map. The wrapper does not repair upstream map coordinates.
Merged rules can have coarser source attribution than the compiler's original
range mappings. The returned map is debugging metadata, not an exact edit map.

Rust errors distinguish options, parsing, minification, printing, and source-map
processing. NAPI converts them to JavaScript errors. Parser warnings are returned
as strings with locations when available. Recovery does not suppress failures in
later processing stages.
