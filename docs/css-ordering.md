# CSS ordering

Generated CSS follows the declaration, class-unit, module, and delivery order
below. Examples use illustrative class names; compiled output carries hashed names.

## Principles

- Stylesheet order and selector specificity decide the cascade. The order of class names
  in the `class` attribute never does, so Stillwind fixes rule order at compile time
  instead of relying on how a component spells classes.
- Origin, importance, cascade layers, specificity and scoping proximity are evaluated
  before source order. Placement resolves remaining ties.
- The reference order is deterministic for the same selected styles, independent of
  module arrival order in development, production, server, and client builds.
- The linker establishes one reference order across producers. Transports preserve its
  cascade while optimization can reorder proven independent declarations.
- Tailwind CSS v4 compatibility is a requirement rather than an aspiration: at L2 the
  package's utilities and variants reproduce Tailwind's order exactly, and at L1 it is
  effectively compatible, so only orderings a user can observe must match.

## The four levels

| Level                     | Decides                               | Governed by                                                                                                           |
| ------------------------- | ------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| L1 declaration order      | declarations inside one rule          | plugin utilities first, then `@stillwind-utility` definition order; `@utility` definitions keep their source position |
| L2 block order            | selector blocks inside one class unit | plain block first, then variant blocks in the canonical variant order, then outside-nested rules                      |
| L3 unit order             | class units inside one module         | composition topology, then source order; inside a call, the base unit before conditional units                        |
| L4 module and chunk order | modules in the delivered CSS          | composition topology, then stable module identity                                                                     |

The levels nest: L1 applies inside a block, L2 inside a class unit, L3 inside a
module, and L4 across modules. All four sit inside the `utilities` layer; the
layer statement itself is authored in document CSS.

## Tailwind CSS v4 compatibility

Ordering compatibility with Tailwind CSS v4 is a requirement for L1 and L2, not a best
effort. A Tailwind project must be able to migrate to Stillwind without any declaration
changing which one wins. That is a requirement about the observable result, not about
the text of the stylesheet, and it covers the package's utilities and variants; authored
CSS keeps whatever order its author wrote.

The two levels meet the requirement differently:

- L2 matches Tailwind exactly. The package's variant definitions are placed in
  Tailwind's variant order, so the emitted block order is the same.
- L1 matches Tailwind effectively. Every ordering a user can observe is the same, except
  between alternatives of one utility in the default `utilityOrder`, and a difference
  that cannot be observed is allowed (both are described under L1).

L3 and L4 are Stillwind contracts. Composition and host transport have no Tailwind
counterpart, so they are specified here instead of matched.

## L1 - declaration order inside one rule

The default is definition-position ordering (`utilityOrder: "authored"`).
Project configuration with `utilityOrder: "tailwind"` explicitly selects Tailwind
property metadata ordering: property indices, descending declaration count, then
numeric-aware candidate spelling. The declarations that a `@utility` body adds with
`@apply` count as if the body contained them, as in Tailwind.

Rule:

- The package's utilities are effectively compatible with Tailwind CSS v4's declaration
  order: every pair of declarations that can affect each other keeps Tailwind's relative
  order, and pairs that cannot affect each other may differ. Alternatives of one utility
  are the exception described below.
- A `@stillwind-utility` definition takes its position from its directive. These
  definitions share one global source order; when they are split across files, the
  package manifest's import order decides the cross-file order. Arbitrary-property
  definitions take positions in the same sequence.
- A `@utility` definition keeps the source position of its name. `@stillwind-utility`
  definitions are reordered only among the slots they already occupy, so a `@utility`
  definition never moves.
- A position belongs to a definition name, and the first definition of a name decides
  it. A definition keeps that position after `@stillwind-undef-utility` removes the
  earlier definitions of the same name, so a replacement stays where the removed
  definition was. A definition with a different name takes its own position, even when
  an undefinition pattern removes the definitions it replaces: `t-a` does not inherit
  the position of `t-*`. The stylesheets in `stillwind/logical/`
  therefore replace definitions under their own names, which keeps every relationship
  between them and the other built-in utilities.
- A `@utility` definition with the complete name of a utility, such as `p-4`, adds to the
  definitions that already accept it, such as `p-*`. The two definitions have different
  names, so each contribution keeps the position of its own definition. `@utility p-4 {
  padding: 3px; }` therefore overrides the padding of the package, and the padding of the
  package still comes before `px-2`. With `utilityOrder: "tailwind"`, each contribution
  is sorted by its own properties instead.
- Utilities that `@plugin` statements define come before every `@stillwind-utility` and
  stylesheet utility, in their source order, wherever the statements appear. A plugin
  supplies defaults, so `size-full` overrides the size of an icon utility from an
  Iconify plugin in either class order.
- Contested shorthand and longhand declarations keep their order; a later declaration
  only replaces an earlier one when the two cannot interact.
- Several definitions can share a name, and therefore a position, while they set
  different properties: `text-*` sets a color or a font size, and `border-*` sets a
  color or a width. Utilities at equal positions compare as in `utilityOrder: "tailwind"`:
  by property indices, descending declaration count, and then numeric-aware candidate
  spelling. `text-base text-sm text-red-50 text-red-100` is therefore in order: font
  sizes come before colors, and `50` comes before `100`.

Why: migrating from Tailwind should not require auditing which declaration wins, so the
package's utilities are required to be effectively compatible with Tailwind - the same
observable result, not the same textual order - and the definitions are positioned with
that goal in mind. Using the definition position as the first sort key keeps the order of
differently named definitions inside the CSS itself, so a reviewer can see where a
utility sits relative to the ones it can affect. A shared name has only one position, so
Tailwind's generated property table orders the utilities within it. Grouping the definitions by feature domain keeps the registry readable; the
price is that properties which cannot affect each other may sit in a different relative
order than in Tailwind, which is unobservable and therefore accepted.

Alternatives of one utility set the same properties to different values, such as
`blur-3xl` and `blur-none`, or `m-3.5` and `-m-1.5`. Only one of them takes effect, and
`conflicting-utilities` reports the pair. With `utilityOrder: "authored"`, the position
of their definitions decides which one wins, and this can differ from Tailwind. With
`utilityOrder: "tailwind"`, their order follows Tailwind.

Utilities that are written to be combined are not alternatives. `space-x-reverse` changes
a variable that `space-x-4` resets, so the definition of each `*-reverse` utility comes
after all definitions of the `space-*` or `divide-*` utility that it changes.

Which pairs must match Tailwind's order, except alternatives of one utility:

- the same property written twice,
- a shorthand and any of its longhands, recursively and including reset longhands, such
  as `margin` and `margin-top`,
- a logical and a physical spelling of the property in the same logical group, such as
  `margin-left` and `margin-inline-start`,
- shorthands that share a longhand, such as `text-wrap` and `white-space` (both write
  `text-wrap-mode`), and
- any declaration against `all`, except custom properties.

Which pairs may differ: declarations that cannot affect each other, such as `color` and
`margin`. Their relative order is unobservable, so the registry keeps its feature-domain
layout instead of copying Tailwind's file order.

Example - both spellings produce the same declaration order for the package's utilities:

```tsx
style("p-4 m-2");
style("m-2 p-4");
```

```css
.sw_x {
  margin: calc(var(--spacing) * 2);
  padding: calc(var(--spacing) * 4);
}
```

Two user-defined utilities keep the order they were written in, because their positions
are their source positions.

## L2 - block order inside one class unit

Rule:

- A class unit may own several selector blocks. The plain block is emitted first, then
  the variant blocks in the canonical variant order, then the rules that exist only
  inside an at-rule from a CSS-defined utility.
- The canonical variant order is the order of the package's `@stillwind-variant`
  definitions - for example `hover` before `disabled` - so it does not depend on how the
  utility string was spelled.
- The canonical order reproduces Tailwind CSS v4's variant order; that compatibility is
  a requirement rather than a preference.
- A block with several variants is placed by its last variant in the canonical order, and
  then by the ones before it. Two breakpoints are different variants, so
  `md:hover:p-4` comes before `lg:p-8`.
- Arbitrary variants follow every registered variant. Two arbitrary variants compare by
  their selector after `&` insertion, as in Tailwind 4.3.3: `[:hover]` compares as
  `&:is(:hover)`, `[.dark_&]` as `.dark &`, and an at-rule such as `[@media_print]` as
  its text. The comparison uses code-point order, so `&:is(:hover)` comes before
  `&>svg`, `.dark &`, and `@media print`.
- A document-level style has no anchor, and it emits a selector without `&` as written.
  Its arbitrary variants still compare by the selector after `&` insertion, so a
  document-level style orders its blocks as `style()` and `@apply` do.

Why: at equal specificity the later block wins, so a canonical variant order is what
makes state precedence deterministic: the state that follows another in the canonical
order is the one that wins, whatever order the utilities were written in. Reproducing
Tailwind's variant order makes that precedence portable - a project that migrates keeps
the same result between states, and authors who already know Tailwind's order can rely
on it here. Placing the definitions in Tailwind's order, instead of mapping a
Stillwind-specific order onto it, keeps the two from drifting apart as variants are
added.

Example - both spellings emit the same block order:

```tsx
style("hover:text-red-500 disabled:text-blue-500");
style("disabled:text-blue-500 hover:text-red-500");
```

```css
.sw_x:hover {
  color: var(--color-red-500);
}
.sw_x:disabled {
  color: var(--color-blue-500);
}
```

A disabled element that is also hovered therefore shows the disabled color, whichever
spelling the author used.

Boundary: L2 applies inside one class unit. Two separate calls follow L3, so the
canonical variant order does not reach across them.

## L3 - unit order inside one module

Rule - a module emits in this order:

1. The definitions the module references (the compiler's `definitions` band). Inside one
   view-transition definition, the group rule carrying the unconditional options
   precedes the rule of each conditioned option, in written order.
2. Style calls in composition order: every base's rules precede the derived call's
   rules, and calls without a dependency relationship keep source order. Composition
   cycles are rejected rather than resolved, because no order can satisfy them.
3. Inside one call: the unconditional base unit first, then the conditional units in
   source order of their literals. Unconditional utilities form one base unit whatever
   argument position they were written in; nested conditions use pre-order (outer before
   inner, consequent before alternate, and
   [table entries](macro-contract.md#table-lookups) in source order). A view transition
   follows the same rule: the class property is one declaration, so the unit that owns
   the element class list references one `var(--slot,)` per guarded use and each guarded
   unit fills its own slot. The resolved list is the union of the slots the element
   declares, so two conditions that hold together contribute both tokens instead of
   replacing one another.

Why: "a conditional delta overrides the base" and "a derived style composes over its
base" must not depend on the class attribute or on argument order. A conditional unit
always owns its own class unit and is never merged into the base unit.

Example - composition sets the band order, conditions order the units inside a band:

```tsx
const base = style("p-2", a && "p-4");
const props = style(base, "m-2", a && "m-4");
```

```css
/* base call, unconditional unit */
._a {
  padding: calc(var(--spacing) * 2);
}
/* base call, conditional unit */
._b {
  padding: calc(var(--spacing) * 4);
}
/* derived call, unconditional unit */
._c {
  margin: calc(var(--spacing) * 2);
}
/* derived call, conditional unit */
._d {
  margin: calc(var(--spacing) * 4);
}
```

Nested conditions keep their source pre-order:

```tsx
style("p-2", a && (b ? "p-4" : "m-2"));
```

```css
/* p-2, the base unit */
._a {
  padding: calc(var(--spacing) * 2);
}
/* a && b, the true branch */
._b {
  padding: calc(var(--spacing) * 4);
}
/* a && !b, the false branch */
._c {
  margin: calc(var(--spacing) * 2);
}
```

Tooling note: each class unit records the conditional tests that select it, outermost to
innermost with polarity or the selected table key, so hosts can invalidate and analyze
conditional style without re-reading the source expression.

## L4 - module and chunk order

The linker closes selections over composition dependencies and places base producers
before derived producers. Unrelated producers use stable module identity order. The same
reference order serves development, single-file builds, SSR partitions and explicit CSS
values.

Optimizers can change physical order only where the resulting cascade is preserved.
Split transports use ordered occurrences from one build manifest; network completion and
JavaScript evaluation order do not assign precedence. Independent builds and manually
rearranged output require an application-level placement policy. See
[CSS emission](css-emission.md) for transport APIs and integration boundaries.

## Reasoning about a conflict

Resolve the cascade first, then apply the level that is still open:

1. Different layers? The layer statement decides.
2. `!important`? Importance decides.
3. Different specificity? The more specific selector wins, whatever the order. Variant
   selectors add specificity, so `._x:hover` beats `._y`.
4. Equal specificity? Order decides: L3 across units (composition, then source order),
   L2 inside one unit (canonical variant order), and L1 inside one rule.

Worked examples:

```tsx
style("text-blue-500", a && "text-red-500");
// a is true: red wins - equal specificity, the conditional unit comes later.

style("hover:text-blue-500", a && "text-red-500");
// hovered: blue wins - the variant selector is more specific, so a later
// conditional unit cannot outrank it. Put the same variant on the conditional
// (`a && "hover:text-red-500"`) to change the outcome.

style("hover:text-blue-500", a && "hover:text-red-500");
// hovered: red wins - same specificity, the conditional unit comes later.
```

Practical guidance:

- Keep utilities that must compete at equal specificity in the same call, so the
  canonical variant order (L2) applies to them.
- A derived rule wins by placement only when earlier cascade criteria tie. See
  [style composition](macro-contract.md#style-composition) for base placement.
- Use the ordered plan when loading split CSS. Independent builds and manual
  rearrangement are outside that ordering domain.
- Do not rely on the order of utilities inside one string to override a variant
  selector; specificity decides that case.
