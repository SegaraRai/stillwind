/**
 * Class and style values that `style.forward()` adds to a `style()` call.
 */

import type { StillwindClassValue } from "./values.ts";

/**
 * The class and style values that `style.forward()` reads. Other keys of the object are
 * ignored, so a component can pass all of its props.
 */
export type StyleForwardProps = {
  /** Class values, joined as `stillwindClsx` joins them. */
  readonly class?: StillwindClassValue;
  /** Class values, joined after `class` as `stillwindClsx` joins them. */
  readonly className?: StillwindClassValue;
  /**
   * Inline style in the form that the framework accepts: declaration text, an object, or,
   * in frameworks that accept them, an array of these values. False, null, and undefined
   * add no style.
   */
  readonly style?: string | object | false | null | undefined;
};

declare const styleForwardBrand: unique symbol;

/**
 * Class and style values that were forwarded. Pass the value directly to `style()` or as
 * the second argument of a `style.recipe()` factory. It cannot be stored for later use.
 */
export interface StyleForward {
  readonly [styleForwardBrand]: true;
}
