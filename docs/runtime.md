# Generated runtime imports

Release compilations import generated helpers from `stillwind/runtime`. Development
compilations import them from `stillwind/runtime/development`. Each output representation
has its own exports, whose names start with the representation's prefix:

| Prefix                     | Class prop  | Style prop | Macro entrypoints                   |
| -------------------------- | ----------- | ---------- | ----------------------------------- |
| `stillwindClassObject`     | `class`     | object     | `preact`, `solid`, `vue`, `vanilla` |
| `stillwindClassString`     | `class`     | string     | `svelte`, `astro`                   |
| `stillwindClassNameObject` | `className` | object     | `react`                             |

Each prefix is followed by `ClassKey`, `StyleKey`, `CustomPropertiesKey`, `Merge`,
`ToFragment`, `StyleValue`, or `Recipe`, such as `stillwindClassObjectMerge`.
`stillwindClsx`, `stillwindCssValue`, `stillwindCustomProperties`, `stillwindEscapedIdentifier`,
and `stillwindViewTransitionName` do not depend on the representation.

Authored macro imports use `stillwind/react`, `stillwind/vanilla`, and the other
framework entrypoints. Source projection and normalization remain framework policies.
Each style call and recipe factory retains the output format of its imported macro
binding. One module can use several output representations. Each import realm imports a
helper once. Representations share the helpers that do not depend on them. Local names
come from one allocator, which appends a numeric suffix when a name is already bound.

The runtime exports ordinary functions and independent symbol keys. Representation
wrappers call shared functions for merging fragments, converting element props, and
serializing styles. Output conventions and symbol keys are passed as a readonly tuple. Its
labels exist only in TypeScript, so configuration field names do not remain in minified
JavaScript. Bundlers can remove unused operations, symbol keys, and representations.
JavaScript modules have no required import side effects; CSS files retain their side effects.

`stillwind/runtime/development` exports every name of `stillwind/runtime` with the same
symbol keys, so generated calls are the same in both modes. Its `Merge`, `ToFragment`,
`Recipe`, `stillwindClsx`, `stillwindCssValue`, and `stillwindViewTransitionName` exports validate
their inputs.
They check fragment ownership, class contributions, and materialized props before merging
or converting them. Dynamic ref attachments that read `.c` call
`stillwindRefClassChecked(ref)` to validate `.c`; release compilations read `ref.c` directly.
When a ref projection, a keyframes use, or a view transition has several candidate
declarations, development compilations select its class with
`stillwindSelectChecked(value, key, classes)`. It rejects a value without a token and a token
that `classes` does not contain, because the value then contradicts its type. Release
compilations read the table directly and add no class for an unknown token. Only the
development module exports these two functions. The generated code evaluates the asset
expression once in either mode.

A development `Recipe` factory checks option values, external class inputs, and selected
fragments each time the factory is called. It rejects a selection that is not an object, and an
option value that the configuration does not name. Undefined, null, false, and the empty
string need no option of that name. Release factories add nothing for an unknown value.
Checked CSS values reject NaN, functions, symbols, and objects without their own text.
Checked class concatenation accepts strings, numbers, bigints, nested arrays, and objects
whose truthy values enable their keys. Booleans, null, and undefined add no class text.
Functions and symbols are rejected. A checked ref must supply a nonempty string in `.c`.
Checked view transitions require a nonempty string token or a record whose `.v` contains that token.

The compiler mode selects these imports. Export conditions and `NODE_ENV` do not select runtime
validation. Production fragment operations assume the compiler's contracts and omit development
checks. Fragment merging keeps contribution order, later authored props and style payloads replace
earlier values, and generated custom properties are applied last. Each output runtime owns its keys;
fragments must be materialized by the runtime that created them.

## Recipe factories

`style.recipe(base?, config?)` compiles utility values and creates a selector using
the `Recipe` export of the output representation, such as `stillwindClassNameObjectRecipe`.
The configuration keeps its JavaScript structure. Each base, option, and compound style
value becomes compiled class text or private fragments. Calls to the returned factory
remain ordinary JavaScript.

With `slots`, the factory returns an object with one selector for each slot and
for `base`. Option values and compound `class` and `className` values may be
objects whose keys name slots. The compiler replaces each value inside such an
object. Compiled fragments have only symbol keys, so the runtime reads an object
with string keys as a slot map. `compoundSlots` entries add their classes to
each listed slot.

```tsx
const button = style.recipe("inline-flex rounded-md", {
  variants: {
    size: {
      small: "px-2 py-1",
      large: "px-4 py-2",
    },
    disabled: {
      false: null,
      true: "opacity-50",
    },
  },
  defaultVariants: {
    size: "small",
    disabled: false,
  },
  compoundVariants: [
    {
      size: ["small", "large"],
      disabled: false,
      class: "hover:shadow-md",
    },
  ],
});

<button {...button({ size: "large" })} />;
```

Import `VariantProps` from the framework entrypoint to extract the factory's
selection props. The type excludes the external `class` and `className` inputs.
Boolean options accept booleans. Undefined selections keep defaults, and null
suppresses the selected axis. Every matching compound contributes in array order.
The factory combines base, selected options in `Object.keys()` order, matching
compounds, and external classes. Variant selections are not forwarded to the element.

Write configuration objects and condition arrays directly in the call. Their keys
must be unique plain static properties; spreads and computed configuration keys are
rejected. The class prop names are reserved axis names. Defaults and compound
conditions must name declared axes and literal options.

Style values accept literal utility strings, expression-free templates, arrays,
boolean/null/undefined literals, ordinary CSS variant objects, and root custom
properties. Utility inputs in the base, variant options, and compound classes cannot
contain JavaScript `&&` or ternary expressions, including inside arrays and CSS
variants. Pass runtime conditions as variant selections. The compiler enforces these
syntax restrictions. TypeScript declarations check value types and cannot distinguish
equivalent expressions. External-class objects, stored input values, declaration uses,
and style composition are unsupported. CSS variants accept only rule inputs. Dynamic
utility construction is rejected.

Custom properties always remain inline, including literals, so later selected
values replace earlier values without conflicting with CSS extraction. Custom-property
values may contain expressions, including `&&` and ternaries. Dynamic values are
captured when the factory is created and obey the ordinary macro purity
contract. Factory calls select captured values without re-evaluating their expressions.
Each call returns fresh framework class and optional style props without fragment
symbols. Recipe results cannot be passed to `style()` for composition.

All options contribute CSS at compilation. The factory performs no utility merging
at runtime. Generated rules follow Stillwind's CSS ordering; competing utilities
from separate values are not guaranteed to reproduce Tailwind's global utility order.
Additional `class` and `className` inputs are external class values and generate no CSS.

## Lowering and materialization

`StyleInput` retains arrays, JavaScript conditionals, custom properties, composition, and rule
inputs. CSS variants contain only `RuleExpression` children. External
classes, ref attachments, custom properties, and composition cannot occur below
a CSS variant. Conditional branches distinguish conjunctions from ternaries.

Lowering resolves the rules in each JavaScript condition region before allocating
its class. Rules without their own runtime identity share that class. A nested
condition starts a new region. Provider rules require their ref marker through
`:where(...)`; only ref attachments add the marker. Finite dynamic declarations
generate every candidate's CSS and select its class through the receiver value.
Singleton candidates can fold to static output.

Fragments carry three channels owned by the output representation:

| Symbol export suffix  | Value                                                   |
| --------------------- | ------------------------------------------------------- |
| `ClassKey`            | Ordered class contributions                             |
| `StyleKey`            | A whole style payload; the last non-null payload wins   |
| `CustomPropertiesKey` | Individual custom properties; later values win per name |

`Merge` recursively visits arrays and
fragments, joins class text without deduplication, and materializes framework props.
Custom properties overlay the whole style payload. `ToFragment` converts a
materialized composition base to a fragment that holds only the base's class. It reads
`class` or `className`, preferring the receiving output's prop unless it is null or
undefined. It ignores the base's style and custom properties. Null, undefined, and false
become an empty fragment, because the static type of a base can omit them. The development
variant rejects other nonobjects.
An existing string style payload is passed through without parsing.

`stillwindCssValue` returns undefined for null and undefined. `Merge` skips undefined custom
properties, so an earlier value with the same name stays. Direct props pass custom properties
through `stillwindCustomProperties`, which removes undefined values, unless the syntax of every
value shows that it is set. Records do not combine an optional custom property with an earlier
property of the same name.

The completed macro always returns framework props. Symbolic fragments remain
inside that macro expression and belong to the output representation and runtime
instance that created their keys. They cannot cross serialization or runtime-instance boundaries.

The fragment compiler chooses direct props, class expressions, or a general merge
under the [macro purity contract](macro-contract.md). It removes empty branches
and flattens compiler-owned sequences when the result preserves class order,
property overwrite precedence, and materialized key order. It keeps opaque
payloads and value-bearing conditionals as boundaries. CSS variant conditions
stay in CSS; JavaScript guards retain their execution scope and short-circuiting.

Retained expression mappings identify each source occurrence independently.
Moving an argument changes its generated position while preserving its original
span. Generated syntax and helpers have synthetic mappings; removed expressions
have no output mapping. Fragment selection does not change CSS order or identity.
