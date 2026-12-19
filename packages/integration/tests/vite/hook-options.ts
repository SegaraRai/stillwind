/**
 * Creates the options that Vite passes to a `transform` hook, for tests and benchmarks that call
 * a Stillwind hook directly.
 *
 * @param id - Module identity that the caller passes as the `id` argument.
 * @returns Options for a TypeScript module that was imported without import attributes.
 */
export function transformOptions(id: string) {
  return {
    moduleType: "ts" as const,
    ...loadOptions(id),
  };
}

/**
 * Creates the options that Vite passes to a `load` hook, for tests that call a Stillwind hook
 * directly.
 *
 * @param id - Module identity that the caller passes as the `id` argument.
 * @returns Options for a module that was imported without import attributes.
 */
export function loadOptions(id: string) {
  return {
    rawId: id,
    attributes: {},
    phase: "evaluation" as const,
  };
}
