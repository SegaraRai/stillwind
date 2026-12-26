import { cleanModuleId, composeFrameworkSourceMap } from "@stillwind/host";
import type { Plugin } from "vite";

import type { EnvironmentOwner, ViteProject } from "./project.ts";

/**
 * Callable form of a Vite load hook, used to wrap either hook representation without changing its
 * options.
 */
type Load = Extract<NonNullable<Plugin["load"]>, Function>;

/**
 * Callable form of a Vite transform hook, used to wrap either hook representation without changing
 * its options.
 */
type Transform = Extract<NonNullable<Plugin["transform"]>, Function>;

/**
 * Original Vue hooks saved before wrapping. Reusing them prevents repeated configuration from
 * composing a wrapper with itself.
 */
const hooks = new WeakMap<
  Plugin,
  {
    load: Plugin["load"] | undefined;
    transform: Plugin["transform"] | undefined;
  }
>();

/**
 * Wraps Vue hooks to compose source maps and reload components with explicit CSS values.
 *
 * Only Vue query results with a source map and a recorded Stillwind map are composed. Repeated
 * calls reuse the saved original hooks. Explicit CSS values require component reloads during
 * template edits so Vue replaces the component's styles.
 *
 * @param plugins - Resolved plugin instances. Hooks on plugins named `vite:vue` are replaced in
 * place.
 * @param project - Project containing Stillwind transforms for the corresponding environment and
 * original Vue file.
 */
export function attachVueHooks(plugins: readonly Plugin[], project: ViteProject): void {
  /**
   * Composes a Vue block's map through the recorded Stillwind transform for its source file.
   *
   * @param result - Original load or transform result, left unchanged when a required map is absent.
   * @param id - Full Vue block identity, including its `vue` query.
   * @param environment - Vite environment whose top-level configuration owns the recorded input.
   * @returns The original result or a copy containing a serialized composed map.
   * @throws If the input map cannot be parsed or the maps cannot be composed.
   */
  const compose = <T extends Awaited<ReturnType<Load>> | Awaited<ReturnType<Transform>>>(
    result: T,
    id: string,
    environment?: EnvironmentOwner,
  ) => {
    if (!result || typeof result !== "object" || !/[?&]vue(?:[=&]|$)/.test(id) || !result.map) {
      return result;
    }
    const generation = environment ? project.forConfig(environment.getTopLevelConfig()) : project;
    const input = generation.inputs(environment?.name).get(cleanModuleId(id));
    if (!input?.sourceMap) {
      return result;
    }
    const map = typeof result.map === "string" ? JSON.parse(result.map) : result.map;
    if (!map.sources?.length) {
      return result;
    }
    return {
      ...result,
      map: JSON.stringify(
        composeFrameworkSourceMap(map, JSON.stringify(input.sourceMap), input.javascript),
      ),
    };
  };

  for (const plugin of plugins) {
    if (plugin.name !== "vite:vue") {
      continue;
    }
    const original = hooks.get(plugin) ?? {
      load: plugin.load,
      transform: plugin.transform,
    };
    hooks.set(plugin, original);
    if (original.load) {
      const hook = original.load;
      const handler = typeof hook === "function" ? hook : hook.handler;
      /**
       * Runs the saved Vue load hook with its original receiver, then composes its map.
       *
       * @param id - Resolver identity passed by Vite.
       * @param args - Remaining load-hook arguments forwarded unchanged.
       * @returns The delegated result with its map composed when the recorded input permits it.
       * @throws If the original hook or map composition fails.
       */
      const wrapped: Load = async function (id, ...args) {
        return compose(await handler.call(this, id, ...args), id, this.environment);
      };
      plugin.load =
        typeof hook === "function"
          ? wrapped
          : {
              ...hook,
              handler: wrapped,
            };
    }
    if (original.transform) {
      const hook = original.transform;
      const handler = typeof hook === "function" ? hook : hook.handler;
      /**
       * Composes Vue's map and reloads components with explicit CSS values on template edits.
       *
       * @param code - Vue block source passed by Vite.
       * @param id - Resolver identity passed by Vite.
       * @param args - Remaining transform-hook arguments forwarded unchanged.
       * @returns Vue's result with a composed map and reloads for components with explicit CSS values.
       * @throws If the original hook or map composition fails.
       */
      const wrapped: Transform = async function (code, id, ...args) {
        const result = compose(await handler.call(this, code, id, ...args), id, this.environment);
        const file = cleanModuleId(id);
        if (id !== file || !file.endsWith(".vue") || !result) {
          return result;
        }
        const generation = this.environment
          ? project.forConfig(this.environment.getTopLevelConfig())
          : project;
        if (!generation.inputs(this.environment?.name).get(file)?.hasModuleCssImport) {
          return result;
        }
        const javascript = (typeof result === "string" ? result : result.code)?.toString();
        if (!javascript) {
          return result;
        }
        const marker = "export const _rerender_only =";
        const declaration = javascript.indexOf(marker);
        if (declaration < 0) {
          return result;
        }
        // Keep the declaration width so Vue's source map remains valid.
        const start = declaration + "export ".length;
        const updated =
          javascript.slice(0, start) +
          "let  " +
          javascript.slice(start + "const".length) +
          "\n_rerender_only = false;\n";
        return typeof result === "string"
          ? { code: updated, map: null }
          : { ...result, code: updated };
      };
      plugin.transform =
        typeof hook === "function"
          ? wrapped
          : {
              ...hook,
              handler: wrapped,
            };
    }
  }
}
