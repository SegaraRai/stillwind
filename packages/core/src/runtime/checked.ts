/** Runtime validation selected explicitly by development compilations. */

import type { StyleCustomPropertyValue } from "../macro/values.ts";
import { classNameObjectOptions, classObjectOptions, classStringOptions } from "./formats.ts";
import {
  forwardFragment,
  isObject,
  mergeFragments,
  toFragment,
  type FragmentRuntimeOptions,
} from "./fragment.ts";
import {
  createRecipe,
  isDefinition,
  optionKey,
  type CompiledRecipeConfig,
  type RecipeSelector,
  type RecipeValue,
} from "./recipe.ts";
import { stillwindClsx, stillwindCssValue, stillwindViewTransitionName } from "./shared.ts";

/**
 * Reads a compiled ref's class token once.
 *
 * @param value - A ref record whose `.c` property contains a nonempty string.
 * @returns The class token.
 * @throws TypeError if the record or token is missing, or the token is empty or not a string.
 */
export function stillwindRefClassChecked(value: unknown): string {
  const token = isObject(value) ? value.c : undefined;
  if (typeof token !== "string" || !token) {
    throw new TypeError("Stillwind received a ref without a class token in .c.");
  }
  return token;
}

/** Names of the asset values whose token each key holds, and of the token itself. */
const assetTokens = {
  c: ["ref", "class token"],
  k: ["keyframes", "animation name"],
  v: ["view transition", "class token"],
} as const;

/**
 * Selects the generated class of a runtime asset value after reading its token once.
 *
 * @param value - A ref, keyframes, or view-transition record.
 * @param key - Property of the record that contains its token.
 * @param classes - Generated class of each declaration that the type of `value` names, by token.
 * @returns The class of the declaration.
 * @throws TypeError if the token is missing, empty, or not a string, or if `classes` has no entry
 * for it. Production code adds no class in the last case.
 */
export function stillwindSelectChecked(
  value: unknown,
  key: keyof typeof assetTokens,
  classes: Readonly<Record<string, string>>,
): string {
  const [asset, name] = assetTokens[key];
  const token = isObject(value) ? value[key] : undefined;
  if (typeof token !== "string" || !token) {
    throw new TypeError(`Stillwind received a ${asset} value without its ${name} in .${key}.`);
  }
  if (!Object.hasOwn(classes, token)) {
    throw new TypeError(
      `Stillwind received the ${asset} value "${token}", which the type of the expression does not include. Check the type assertions and annotations of the value.`,
    );
  }
  return classes[token]!;
}

/**
 * Validates external class inputs before concatenating them.
 *
 * @param values - Strings, numbers, bigints, nested arrays, or objects whose truthy entries enable their keys.
 * Booleans, null, and undefined add no text.
 * @returns Class text in contribution order without deduplication.
 * @throws TypeError when an input or nested array contains a function or symbol.
 */
export function stillwindClsxChecked(...values: readonly unknown[]): string {
  function check(value: unknown): void {
    if (value == null || ["string", "number", "bigint", "boolean"].includes(typeof value)) {
      return;
    }
    if (Array.isArray(value)) {
      value.forEach(check);
      return;
    }
    if (isObject(value)) {
      return;
    }
    throw new TypeError(`Stillwind received an unsupported class value: ${typeof value}.`);
  }
  values.forEach(check);
  return stillwindClsx(...values);
}

/**
 * Rejects a selection that production code ignores or cannot read.
 *
 * @param props - First argument of a recipe selector. Undefined selects the defaults.
 * @param variants - Compiled option maps of the recipe.
 * @throws TypeError when `props` is not an object, or when a choice names no option. Undefined,
 * null, false, and the empty string are valid without an option of that name.
 */
function checkSelection(
  props: unknown,
  variants: NonNullable<CompiledRecipeConfig["variants"]>,
): void {
  if (props === undefined) {
    return;
  }
  if (!isObject(props)) {
    throw new TypeError("Stillwind expected the options of a recipe as an object.");
  }
  for (const [axis, choices] of Object.entries(variants)) {
    const supplied = props[axis];
    if (supplied == null || supplied === false || supplied === "") {
      continue;
    }
    const key = optionKey(supplied);
    const named = typeof key === "string" || typeof key === "number";
    if (!named || !Object.hasOwn(choices, key)) {
      throw new TypeError(
        `Stillwind received ${named ? `"${key}"` : `a value of type ${typeof key}`} for the recipe option "${axis}", which accepts ${Object.keys(
          choices,
        )
          .map((name) => `"${name}"`)
          .join(", ")}.`,
      );
    }
  }
}

/**
 * Creates a recipe selector that validates option values, external classes, and selected fragment
 * channels. The selector throws TypeError for inputs rejected by `checkSelection`,
 * `stillwindClsxChecked`, or `mergeFragmentsChecked`.
 *
 * @param options - Framework conventions and the keys of the runtime that created the fragments.
 * @param base - Compiled styles included in every selection.
 * @param config - Immutable compiled option maps, defaults, and compound conditions.
 * @returns A selector with the same selection and props behavior as `createRecipe`.
 */
export function createRecipeChecked(
  options: FragmentRuntimeOptions,
  base?: RecipeValue,
  config?: CompiledRecipeConfig,
) {
  const definition = config ?? (isDefinition(base) ? base : undefined);
  const variants = definition?.variants ?? {};
  const checked =
    (select: RecipeSelector): RecipeSelector =>
    (props, forwarded) => {
      checkSelection(props, variants);
      return select(props, forwarded);
    };
  const select = checked(
    createRecipe(options, base, config, stillwindClsxChecked, mergeFragmentsChecked),
  );
  if (!definition?.slots) {
    return select;
  }
  return (props?: Readonly<Record<string, unknown>>, forwarded?: unknown) =>
    Object.fromEntries(
      Object.entries(select(props, forwarded)).map(([slot, selector]) => [
        slot,
        checked(selector as RecipeSelector),
      ]),
    );
}

/**
 * Validates fragment channels before materializing framework props.
 *
 * @param options - The receiving framework's conventions and distinct fragment keys.
 * @param values - Inputs accepted by `mergeFragments`.
 * @returns The same props as `mergeFragments` for valid inputs.
 * @throws TypeError for foreign symbol keys, unconverted class props, or a non-null class channel that is not a string.
 */
export function mergeFragmentsChecked(
  options: FragmentRuntimeOptions,
  values: readonly unknown[],
): Record<string, unknown> {
  const [
    ,
    ,
    stillwindClassKey,
    stillwindStyleKey,
    stillwindCustomPropertiesKey,
    stillwindForwardKey,
  ] = options;
  const keys = new Set([
    stillwindClassKey,
    stillwindStyleKey,
    stillwindCustomPropertiesKey,
    stillwindForwardKey,
  ]);

  function check(value: unknown): void {
    if (Array.isArray(value)) {
      value.forEach(check);
      return;
    }
    if (!isObject(value)) {
      return;
    }
    const symbols = Object.getOwnPropertySymbols(value);
    if (symbols.some((key) => !keys.has(key))) {
      throw new TypeError("Stillwind received a fragment from a different runtime instance.");
    }
    if (
      !symbols.some((key) => keys.has(key)) &&
      (Object.hasOwn(value, "class") || Object.hasOwn(value, "className"))
    ) {
      throw new TypeError(
        "Stillwind received a materialized props object; convert it with the ToFragment helper of its output format first.",
      );
    }
    const classes = value[stillwindClassKey];
    if (classes != null && typeof classes !== "string") {
      throw new TypeError("Stillwind received a fragment with a non-string class value.");
    }
  }

  values.forEach(check);
  return mergeFragments(options, values);
}

/**
 * Validates a composition base before converting it to a class-only fragment.
 *
 * @param options - The receiving framework's conventions and distinct fragment keys.
 * @param value - A props object, a fragment belonging to this runtime, or null, undefined, or
 * false for no base.
 * @returns The result of `toFragment` for the value.
 * @throws TypeError when the value is another nonobject, such as a string.
 */
export function toFragmentChecked(
  options: FragmentRuntimeOptions,
  value: unknown,
): Record<PropertyKey, unknown> {
  if (value === null || value === undefined || value === false || isObject(value)) {
    return toFragment(options, value);
  }
  throw new TypeError("Stillwind expected a materialized props object.");
}

/**
 * Validates forwarded props before converting them to a forwarded fragment.
 *
 * @param options - The receiving framework's conventions and distinct fragment keys.
 * @param value - Received props, or null or undefined for no forwarded props.
 * @param styleArrays - Whether the framework accepts an array of style values.
 * @returns The result of `forwardFragment` for valid props.
 * @throws TypeError when the value is neither an object nor null or undefined, when a class
 * value is rejected by `stillwindClsxChecked`, or when the style is not a string, an object,
 * false, null, undefined, or, with `styleArrays`, an array.
 */
export function forwardFragmentChecked(
  options: FragmentRuntimeOptions,
  value: unknown,
  styleArrays: boolean,
): Record<PropertyKey, unknown> {
  if (value == null) {
    return {};
  }
  if (!isObject(value)) {
    throw new TypeError("Stillwind expected forwarded props as an object.");
  }
  stillwindClsxChecked(value.class, value.className);
  const style = value.style;
  if (
    style != null &&
    style !== false &&
    typeof style !== "string" &&
    !(isObject(style) && (!Array.isArray(style) || styleArrays))
  ) {
    throw new TypeError(
      styleArrays
        ? "Stillwind expected a forwarded style as a string, an object, or an array."
        : "Stillwind expected a forwarded style as a string or an object.",
    );
  }
  return forwardFragment(options, value, styleArrays);
}

/**
 * Converts a dynamic value as `stillwindCssValue` does, but rejects values whose text cannot be CSS.
 * NaN usually comes from a failed calculation. Infinity stays valid, because CSS math functions
 * accept it as a keyword. An object stays valid when it defines its own text, such as a
 * `CSSUnitValue`.
 *
 * @param value - A value accepted by `stillwindCssValue`.
 * @returns The result of `stillwindCssValue` for the value.
 * @throws TypeError when the value is NaN, a function, a symbol, or an object without its own text.
 */
export function stillwindCssValueChecked(value: StyleCustomPropertyValue): string | undefined {
  if (Number.isNaN(value)) {
    throw new TypeError("Stillwind received NaN as a custom property value.");
  }
  const text =
    typeof value === "function" || typeof value === "symbol" ? undefined : stillwindCssValue(value);
  if (value != null && (text === undefined || (isObject(value) && text.startsWith("[object ")))) {
    throw new TypeError(
      `Stillwind received a value of type ${typeof value} as a custom property value.`,
    );
  }
  return text;
}

/**
 * Names a keyed view transition after reading its token once.
 *
 * @param value - A nonempty class token or a record whose `.v` contains that token.
 * @param key - A key appended after a hyphen using `String`.
 * @returns The token and key escaped as one CSS identifier.
 * @throws TypeError when the token is missing, empty, or not a string.
 */
export function stillwindViewTransitionNameChecked(value: unknown, key: string | number): string {
  const token = typeof value === "string" ? value : isObject(value) ? value.v : undefined;
  if (typeof token !== "string" || !token) {
    throw new TypeError("Stillwind received a view transition without a class token.");
  }
  return stillwindViewTransitionName(token, key);
}

/** Checks fragment ownership and class contributions before materializing `class` and object styles. */
export function stillwindClassObjectMergeChecked(
  ...values: readonly unknown[]
): Record<string, unknown> {
  return mergeFragmentsChecked(classObjectOptions, values);
}

/** Rejects values other than a base or no base before creating a class-only fragment. */
export function stillwindClassObjectToFragmentChecked(
  value: unknown,
): Record<PropertyKey, unknown> {
  return toFragmentChecked(classObjectOptions, value);
}

/** Checks forwarded class and style values for a framework without style arrays. */
export function stillwindClassObjectForwardChecked(value: unknown): Record<PropertyKey, unknown> {
  return forwardFragmentChecked(classObjectOptions, value, false);
}

/** Checks forwarded class and style values for a framework that accepts style arrays. */
export function stillwindClassObjectForwardArraysChecked(
  value: unknown,
): Record<PropertyKey, unknown> {
  return forwardFragmentChecked(classObjectOptions, value, true);
}

/** Checks external classes and selected fragments before materializing recipe props with `class` and object styles. */
export function stillwindClassObjectRecipeChecked(
  base?: RecipeValue,
  config?: CompiledRecipeConfig,
) {
  return createRecipeChecked(classObjectOptions, base, config);
}

/** Checks fragment ownership and class contributions before materializing `class` and string styles. */
export function stillwindClassStringMergeChecked(
  ...values: readonly unknown[]
): Record<string, unknown> {
  return mergeFragmentsChecked(classStringOptions, values);
}

/** Rejects values other than a base or no base before creating a class-only fragment. */
export function stillwindClassStringToFragmentChecked(
  value: unknown,
): Record<PropertyKey, unknown> {
  return toFragmentChecked(classStringOptions, value);
}

/** Checks forwarded class and style values for a framework without style arrays. */
export function stillwindClassStringForwardChecked(value: unknown): Record<PropertyKey, unknown> {
  return forwardFragmentChecked(classStringOptions, value, false);
}

/** Checks external classes and selected fragments before materializing recipe props with `class` and string styles. */
export function stillwindClassStringRecipeChecked(
  base?: RecipeValue,
  config?: CompiledRecipeConfig,
) {
  return createRecipeChecked(classStringOptions, base, config);
}

/** Checks fragment ownership and class contributions before materializing `className` and object styles. */
export function stillwindClassNameObjectMergeChecked(
  ...values: readonly unknown[]
): Record<string, unknown> {
  return mergeFragmentsChecked(classNameObjectOptions, values);
}

/** Rejects values other than a base or no base before creating a class-only fragment. */
export function stillwindClassNameObjectToFragmentChecked(
  value: unknown,
): Record<PropertyKey, unknown> {
  return toFragmentChecked(classNameObjectOptions, value);
}

/** Checks forwarded class and style values for a framework without style arrays. */
export function stillwindClassNameObjectForwardChecked(
  value: unknown,
): Record<PropertyKey, unknown> {
  return forwardFragmentChecked(classNameObjectOptions, value, false);
}

/** Checks external classes and selected fragments before materializing recipe props with `className` and object styles. */
export function stillwindClassNameObjectRecipeChecked(
  base?: RecipeValue,
  config?: CompiledRecipeConfig,
) {
  return createRecipeChecked(classNameObjectOptions, base, config);
}
