import { cleanModuleId, compilerModuleId } from "@stillwind/host";

/** Shared stylesheet alias resolved to the environment's development runtime or production carrier. */
export const virtualCssId = "virtual:stillwind.css";

/** Resolved runtime identity recognized before registry-backed modules. */
export const runtimeId = "\0stillwind:runtime";

/** Resolved prefix for explicit module CSS values issued by ModuleRegistry. */
export const valuePrefix = "\0stillwind:value:";

/** Resolved prefix for stylesheet fragment references issued by ModuleRegistry. */
export const fragmentPrefix = "\0stillwind:fragment:";

/** Resolved prefix for CSS-only source projection references. */
export const projectionPrefix = "\0stillwind:projection:";

/** Resolved prefix for producer registration modules. */
export const producerPrefix = "\0stillwind:producer:";

/** Public alias used by generated producer modules to import the environment runtime. */
export const runtimeSpecifier = "virtual:stillwind/runtime";

/**
 * Derives a compiler identity while retaining the source identity's query or fragment suffix.
 *
 * @param root - Absolute project root used by compilerModuleId.
 * @param id - Full source resolver identity.
 * @returns The compiler identity of the cleaned path followed by its original suffix.
 */
export function sourceModuleId(root: string, id: string): string {
  const file = cleanModuleId(id);
  return compilerModuleId(root, file) + id.slice(file.length);
}

/**
 * Query parameters with which a framework loads the unchanged text of a source file and splits it
 * in a later transform. Stillwind's pre transform runs before these transforms, so it receives the
 * whole file under each of these queries.
 *
 * - `tsr-split` and `tsr-shared`: TanStack Router route code splitting.
 * - `route-chunk`: React Router route module splitting.
 * - `pick`: SolidStart route export selection.
 * - `macro`: Nuxt page metadata extraction.
 */
const copyQueryParameters = new Set(["tsr-split", "tsr-shared", "route-chunk", "pick", "macro"]);

/**
 * Selects the source identity under which a framework's copy of a file is compiled.
 *
 * The server can render the whole file while the client renders a split copy, so the file and its
 * copies must generate the same class names. A parameter that selects other text, such as Vue's
 * `type`, keeps the full identity.
 *
 * @param id - Full Vite identity, including any query.
 * @returns The identity without its query when the query contains at least one parameter of
 * `copyQueryParameters` and otherwise only those parameters and `lang` hints such as `lang.tsx`.
 * Any other identity is returned unchanged.
 */
export function copySourceId(id: string): string {
  const file = cleanModuleId(id);
  if (id[file.length] !== "?") {
    return id;
  }
  const names = [...new URLSearchParams(id.slice(file.length + 1)).keys()];
  return names.some((name) => copyQueryParameters.has(name)) &&
    names.every((name) => copyQueryParameters.has(name) || /^lang(?:\.\w+)?$/.test(name))
    ? file
    : id;
}

/**
 * Selects the stylesheet manifest key of a compiler module identity.
 *
 * @param moduleId - Compiler module identity, which may end with the query of its source.
 * @returns The identity without its query, which is the source path relative to the project root
 * for a file.
 */
export function manifestKey(moduleId: string): string {
  const query = moduleId.indexOf("?");
  return query < 0 ? moduleId : moduleId.slice(0, query);
}
