/** Framework macros and the placeholders that the compiler replaces. */

import type { StyleCssInput, StyleCssOptions } from "./css.ts";
import type { StyleForward, StyleForwardProps } from "./forward.ts";
import type { CheckedStyleInputs, StyleArgument } from "./input.ts";
import type { StyleKeyframes, StyleKeyframesDefinition } from "./keyframes.ts";
import type { StyleOutput, StyleResult } from "./output.ts";
import type { StyleRefProjection } from "./projection.ts";
import type {
  RecipeClassProps,
  RecipeConfig,
  RecipeDefinition,
  RecipeInput,
  RecipeResult,
  RecipeSelection,
  RecipeSlotConfig,
  RecipeSlotDefinition,
  RecipeSlotName,
  RecipeSlots,
  RecipeSlotVariantsOf,
  RecipeVariants,
} from "./recipe.ts";
import type { AnchorScope, StyleRef, StyleVariantKey } from "./refs.ts";
import type { StyleViewTransition, StyleViewTransitionDefinition } from "./view-transition.ts";
import type { StyleStoredVariant } from "./when.ts";

/**
 * Internal use only. The compiler inserts this identity argument in source used by the
 * TypeScript checker. Application code must not construct or pass it.
 *
 * @internal
 */
export type StillwindDeclarationIdentity<Id extends string> = {
  readonly __stillwindDeclarationIdentity: Id;
};

/**
 * Compile-time UI declarations with pure value expressions.
 *
 * Only completed style calls and declaration macros produce reusable values.
 * Projections require their supported style input positions. Ref variants require
 * computed variant keys or utility template substitutions.
 *
 * Each argument expression must return an equivalent value for the same inputs and must
 * not mutate shared data or perform observable effects, including through callees,
 * getters, or value conversion. Calls need no PURE annotation. Functions may mutate
 * fresh local data used only to compute their result.
 *
 * Evaluation order and count are not API guarantees: unused expressions may be omitted
 * and class/value conversions may be combined. Do not rely on exceptions from unused
 * expressions. Read time/randomness and perform I/O, state updates, Hooks, await/yield,
 * imports, JSX, and class initialization outside the macro. Pass their resulting
 * values. Reactive reads stay in the current computation scope and must not be used
 * only to establish a subscription.
 *
 * Names, utility definitions, animation options, and selector/query arguments are
 * static declarations. Dynamic identity selectors and view-transition keys obey the
 * same value-expression contract. Declaration-identity overloads are internal checker
 * metadata.
 */
export type StyleMacro<Props = object> = StyleMacroWithoutForward<Props> & {
  /**
   * Adds class and style values that were made outside `style()`, such as the props that a
   * component received or a helper result, to a `style()` call after all of its other
   * arguments.
   *
   * Write the call directly as an argument of `style()` or as the second argument of a
   * `style.recipe()` factory. The forwarded classes come after the call's classes, and the
   * forwarded style applies after the call's style and custom properties, whatever the
   * argument position. Several forwarded values apply their styles in argument order, and
   * CSS order, not argument order, decides which of their classes wins. For values that
   * contain only classes, a `class` field is enough.
   *
   * @param props - An object with `class`, `className`, or `style` keys, such as
   * `{ className, style }` or a whole props object. Null and undefined add nothing. When a
   * whole props object is passed, do not spread the same props onto the element after the
   * result, because they would replace its class and style.
   * @returns A value that only `style()` and `style.recipe()` factories accept.
   */
  forward(props: StyleForwardProps | null | undefined): StyleForward;
};

/**
 * The `style` macro of an entrypoint whose framework has no component props, such as
 * Lit, Alpine, and vanilla DOM code. It has every member of {@link StyleMacro} except
 * `forward()`.
 */
export type StyleMacroWithoutForward<Props = object> = {
  /**
   * Compiles static utility branches and combines them with inline custom
   * properties, external classes, and completed style props.
   *
   * Value expressions must obey the purity contract of {@link StyleMacro}. Projection
   * and animation-use calls must appear directly at supported input positions. Ref
   * variants require computed keys or utility template substitutions.
   *
   * @param inputs - One or more rule and class inputs in composition order. Custom
   * properties replace earlier values, and classes are concatenated. Utility construction
   * must be static, and invalid utilities or unsupported syntax cause compilation errors.
   * A spread argument must be an array literal.
   * @returns Framework props that may be stored, exported, passed, returned, or spread
   * onto an element. Store this result before passing it to another `style()` call.
   * Direct nested calls are rejected. The class prop is optional. The optional style
   * prop is present in the type when inputs include custom properties, participant
   * naming, or composed props that may contain inline style. CSS is emitted at build
   * time.
   */
  <Inputs extends readonly [StyleArgument, ...StyleArgument[]]>(
    ...inputs: Inputs & CheckedStyleInputs<Inputs>
  ): StyleResult<string, StyleOutput<Props, Inputs>>;

  /**
   * Internal use only. The checker supplies the final identity argument to track the
   * completed props value. Application code must use the overload without it.
   *
   * @param inputs - Style inputs followed by the declaration identity inserted by the compiler.
   * The public overload validates authored inputs. This overload adds identity tracking for the checker.
   * @returns The composed style props with the supplied declaration identity.
   * @internal
   */
  <Inputs extends readonly StyleArgument[], Id extends string>(
    ...inputs: [...Inputs, StillwindDeclarationIdentity<Id>]
  ): StyleResult<Id, StyleOutput<Props, Inputs>>;

  /**
   * Declares an unlabeled DOM identity in a binding initializer.
   * Passing the declaration to `style()` attaches its marker to that element.
   *
   * @returns A reusable ref declaration that may be stored, exported, passed, returned,
   * or conditionally selected. Its identity belongs to the declaration site. Repeated
   * evaluation does not allocate new CSS identities.
   */
  ref(): StyleRef;

  /**
   * Declares a labeled DOM identity in a binding initializer.
   * Passing the declaration to `style()` attaches its marker to that element.
   *
   * @param label - A string literal used in generated names. Empty text omits the
   * label. Labels do not determine declaration identity.
   * @returns A reusable ref declaration that may be stored, exported, passed, returned,
   * or conditionally selected. Repeated evaluation keeps its identity.
   */
  ref(label: string): StyleRef;

  /**
   * Internal use only. The checker supplies identity for an unlabeled ref declaration.
   * Application code must use `ref()` without this argument.
   *
   * @internal
   */
  ref<const Id extends string>(identity: StillwindDeclarationIdentity<Id>): StyleRef<Id>;

  /**
   * Internal use only. The checker supplies identity for a labeled ref declaration.
   * Application code must use `ref(label)` without the identity argument.
   *
   * @internal
   */
  ref<const Id extends string>(
    label: string,
    identity: StillwindDeclarationIdentity<Id>,
  ): StyleRef<Id>;

  /**
   * Declares a local animation in a binding initializer and assigns its CSS name.
   *
   * Apply it by calling the returned declaration with literal options directly inside
   * `style()`. The animation use cannot be stored for later consumption.
   *
   * @param definition - A direct static object with frame utility strings, optional
   * media/supports replacement bodies, and an optional literal label. Invalid frame
   * syntax or utilities cause compilation errors.
   * @returns A reusable keyframes declaration that may be stored, exported, passed,
   * returned, or conditionally selected. Its identity belongs to the declaration site.
   */
  keyframes(definition: StyleKeyframesDefinition): StyleKeyframes;

  /**
   * Internal use only. The checker supplies identity for a keyframes declaration.
   * Application code must use `keyframes(definition)` without the identity argument.
   *
   * @internal
   */
  keyframes<const Id extends string>(
    definition: StyleKeyframesDefinition,
    identity: StillwindDeclarationIdentity<Id>,
  ): StyleKeyframes<Id>;

  /**
   * Declares view transition phases in a binding initializer and assigns their class.
   *
   * Pass the declaration to `style()` to mark participants, or call `.for(key)`
   * directly inside `style()` to also name them. The naming use cannot be stored.
   *
   * @param definition - A direct static object with at least one literal phase
   * string and an optional literal label. Invalid phases, utilities, or condition
   * variants cause compilation errors.
   * @returns A reusable transition declaration that may be stored, exported, passed,
   * returned, or conditionally selected. Its identity belongs to the declaration site.
   */
  viewTransition(definition: StyleViewTransitionDefinition): StyleViewTransition;

  /**
   * Internal use only. The checker supplies identity for a view transition declaration.
   * Application code must use `viewTransition(definition)` without the identity argument.
   *
   * @internal
   */
  viewTransition<const Id extends string>(
    definition: StyleViewTransitionDefinition,
    identity: StillwindDeclarationIdentity<Id>,
  ): StyleViewTransition<Id>;

  /**
   * Stores variant sequences in a binding initializer for later use in `style()`.
   *
   * Use the result as a computed variant key, as a variant segment followed by `:` in
   * a utility template, or in the argument of another `style.when()`. Each use means
   * the same as writing the sequence directly at that position, so the sequence obeys
   * the same rules as a variant key written in `style()`. A use must resolve to one
   * declaration. The compiler replaces the call with `undefined`.
   *
   * With several arguments, the stored variant matches when any argument matches. A
   * use means the same as writing the use once for each argument, in argument order.
   *
   * @param variants - Static variant sequences. Each one is a string literal such as
   * `"hover:md"`, a ref variant call or tag with optional `.in()` calls, a container
   * variant, another stored variant, or a template literal whose substitutions are
   * complete variant segments. The final `:` is optional. Invalid sequences produce
   * lint findings.
   * @returns A stored variant that may be stored, exported, imported, and passed.
   */
  when(
    ...variants: [string | StyleVariantKey, ...(string | StyleVariantKey)[]]
  ): StyleStoredVariant;

  /**
   * Internal use only. The checker supplies identity for a stored variant declaration.
   * Application code must use `when(...variants)` without the identity argument.
   *
   * @internal
   */
  when<const Id extends string>(
    ...variants: [
      string | StyleVariantKey,
      ...(string | StyleVariantKey)[],
      StillwindDeclarationIdentity<Id>,
    ]
  ): StyleStoredVariant<Id>;

  /**
   * Adds anchor-scope without requiring a ref marker on the element.
   *
   * Use this call directly in a style input. The argument follows the same literal
   * keyword or array rules as `ref.asAnchor`. An empty array emits no declaration.
   * The returned projection cannot be stored, exported, passed, or returned for later
   * consumption.
   *
   * @param scope - A literal `"all"`, `"none"`, or array of refs. All possible
   * identities of each entry are included. Empty arrays and duplicate identities
   * produce lint findings.
   * @returns Rule input that supplies anchor-scope when consumed by `style()`.
   */
  anchorScope(scope: AnchorScope): StyleRefProjection;

  /**
   * Returns the media query list of variants, such as for `window.matchMedia()`.
   *
   * The compiler replaces the call with a string, so the result can be stored, exported,
   * and passed. The string has no `@media` or braces. Write the call outside other macro
   * calls.
   *
   * @param variants - String literals of variants whose definitions contain only media
   * conditions, with an optional final `:`. The variants of one argument must all hold,
   * and the arguments are alternatives: `media("sm:motion-reduce", "print")` matches a
   * wide screen with reduced motion, or print. An argument that does not resolve or that
   * contains another kind of condition, such as `hover`, matches nothing and produces a
   * lint finding.
   * @returns A media query list. It is `"not all"` when no argument can match.
   */
  media(...variants: [string, ...string[]]): string;

  /**
   * Returns a stylesheet built from utilities, such as for a shadow root.
   *
   * The compiler replaces the call with a string, so the result can be stored,
   * exported, and passed, for example to `CSSStyleSheet.replaceSync()`. The call adds
   * nothing to the document stylesheet. The string contains the rules and the theme
   * values, keyframes, and custom-property support that they need, placed by the
   * selected `@stillwind-css-template`. It never contains preflight.
   *
   * A selector-replacing variant, such as `host:`, `[:host]:`, or `[button]:`, selects
   * the element that a utility styles. Utilities without one need the `selector`
   * option, or are omitted with a lint finding. Write the call outside other macro
   * calls.
   *
   * @param inputs - One or more static utility strings, arrays, and variant groups. A
   * final object whose keys are only `template` and `selector` is the options.
   * @returns Stylesheet text.
   */
  css(...inputs: [StyleCssInput, ...StyleCssInput[]]): string;

  /**
   * Returns a stylesheet built from utilities, with the options in the last argument.
   *
   * @param inputs - Static utility inputs followed by the options object. The options
   * may be the only argument: the string then contains only the CSS of the template.
   * @returns Stylesheet text.
   */
  css(...inputs: [...StyleCssInput[], StyleCssOptions]): string;

  /**
   * Compiles a recipe definition with slots from a configuration object alone, as in
   * tailwind-variants. `base` adds styles to the `base` slot. The factory and slot functions
   * behave as with a separate base argument. A separate base argument cannot be combined with
   * `base` in the configuration.
   *
   * @param definition - Static base, slots, variants, defaults, compound variants, and compound
   * slots.
   * @returns A reusable factory returning an object of slot functions.
   */
  recipe<
    Slots extends RecipeSlots,
    Variants extends RecipeSlotVariantsOf<Slots> = Record<never, never>,
  >(
    definition: RecipeSlotDefinition<Slots, Variants>,
  ): (
    props?: RecipeSelection<Variants> & RecipeClassProps,
    forwarded?: StyleForward,
  ) => {
    readonly [Slot in RecipeSlotName<Slots>]: (
      props?: RecipeSelection<Variants> & RecipeClassProps,
      forwarded?: StyleForward,
    ) => RecipeResult<Props>;
  };

  /**
   * Compiles a recipe definition with slots and returns a function that selects props for each
   * slot. The first argument adds styles to the `base` slot. Calling the factory returns one
   * function for each slot in `slots` and for `base`. The classes and the `style.forward()`
   * value passed to the factory apply to the `base` slot. A slot function accepts variant
   * choices that replace the factory's choices, its own classes, and its own `style.forward()`
   * value.
   *
   * @param base - Styles included in the `base` slot of every selection.
   * @param config - Static slots, variants, defaults, compound variants, and compound slots.
   * @returns A reusable factory returning an object of slot functions.
   */
  recipe<
    Slots extends RecipeSlots,
    Variants extends RecipeSlotVariantsOf<Slots> = Record<never, never>,
  >(
    base: RecipeInput,
    config: RecipeSlotConfig<Slots, Variants>,
  ): (
    props?: RecipeSelection<Variants> & RecipeClassProps,
    forwarded?: StyleForward,
  ) => {
    readonly [Slot in RecipeSlotName<Slots>]: (
      props?: RecipeSelection<Variants> & RecipeClassProps,
      forwarded?: StyleForward,
    ) => RecipeResult<Props>;
  };

  /**
   * Compiles a recipe definition from a configuration object alone, as in tailwind-variants.
   * `base` holds the styles included in every selection. The factory behaves as with a separate
   * base argument. A separate base argument cannot be combined with `base` in the configuration.
   *
   * @param definition - Static base, variants, defaults, and compound conditions.
   * @returns A reusable factory returning fresh framework class and style props.
   */
  recipe<Variants extends RecipeVariants = Record<never, never>>(
    definition: RecipeDefinition<Variants>,
  ): (
    props?: RecipeSelection<Variants> & RecipeClassProps,
    forwarded?: StyleForward,
  ) => RecipeResult<Props>;

  /**
   * Compiles a recipe definition and returns a function that selects element props.
   * Write the configuration and utility inputs directly in the call. Utility inputs
   * cannot contain `&&` or ternary expressions. Pass runtime conditions as variant
   * selections. Custom properties remain inline and value expressions obey this
   * macro's purity contract.
   *
   * @param base - Optional styles included in every selection.
   * @param config - Static variants, defaults, and compound conditions.
   * @returns A reusable factory returning fresh framework class and style props.
   * Its results cannot be passed to style() for composition. The factory's optional
   * second argument is a `style.forward()` value, which applies after the selected
   * styles.
   */
  recipe<Variants extends RecipeVariants = Record<never, never>>(
    base?: RecipeInput,
    config?: RecipeConfig<Variants>,
  ): (
    props?: RecipeSelection<Variants> & RecipeClassProps,
    forwarded?: StyleForward,
  ) => RecipeResult<Props>;
};

function uncompiledMacroError(name: string): Error {
  return new Error(
    `Stillwind ${name}() is a compile-time macro and cannot run uncompiled. ` +
      "Configure the Stillwind build integration (placed before JSX transforms) or test runner plugin. " +
      "See node_modules/stillwind/docs/integrations.md.",
  );
}

/**
 * Internal use only. Builds the placeholder exported by each framework entrypoint.
 * The compiler replaces supported macro calls before the application runs.
 *
 * @returns A fresh callable object with declaration and scope methods. Calling the
 * object or any of these methods throws an Error about missing integration. Creating
 * the placeholder itself does not execute any macro or generate CSS.
 *
 * @internal
 */
export function createStyleMacro<Props>(): StyleMacro<Props> {
  return Object.assign(
    (): never => {
      throw uncompiledMacroError("style");
    },
    {
      anchorScope(): never {
        throw uncompiledMacroError("style.anchorScope");
      },
      ref(): never {
        throw uncompiledMacroError("style.ref");
      },
      keyframes(): never {
        throw uncompiledMacroError("style.keyframes");
      },
      viewTransition(): never {
        throw uncompiledMacroError("style.viewTransition");
      },
      when(): never {
        throw uncompiledMacroError("style.when");
      },
      recipe(): never {
        throw uncompiledMacroError("style.recipe");
      },
      media(): never {
        throw uncompiledMacroError("style.media");
      },
      css(): never {
        throw uncompiledMacroError("style.css");
      },
      forward(): never {
        throw uncompiledMacroError("style.forward");
      },
    },
  );
}
