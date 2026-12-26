import { object } from "./validation.ts";

/**
 * Merges objects recursively. Undefined preserves previous values, arrays and promises are
 * replaced, and a changed provider kind replaces that provider's complete configuration.
 *
 * @param base - Settings to preserve where overrides omit a value.
 * @param overrides - Fields to merge or replace. Neither input is modified.
 * @returns Merged settings. Unchanged values and replacement arrays can share input references.
 */
export function mergeConfig<T extends object>(
  base: T,
  overrides: {
    readonly [Key in keyof T]?: T[Key] | undefined;
  },
): T {
  return mergeValue(base, overrides) as T;
}

/**
 * Merges object fields recursively while treating other values as replacements.
 *
 * @param base - Existing value. It is retained when the override is undefined.
 * @param override - Replacement or fields to merge. A changed, defined `kind` replaces the whole object.
 * @returns The original value, replacement value, or a new merged object. Nested values may share
 * input references, and neither input is mutated.
 */
function mergeValue(base: unknown, override: unknown): unknown {
  if (override === undefined) {
    return base;
  }
  if (
    !object(base) ||
    !object(override) ||
    typeof base.then === "function" ||
    typeof override.then === "function" ||
    (override.kind !== undefined && base.kind !== override.kind)
  ) {
    return override;
  }
  const result = { ...base };
  for (const [key, value] of Object.entries(override)) {
    if (value !== undefined) {
      result[key] = mergeValue(base[key], value);
    }
  }
  return result;
}
