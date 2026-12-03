import type { Plugin } from "vite";

import { copySourceId } from "./module-ids.ts";
import type { ViteProject } from "./project.ts";

/**
 * Creates the build transform that detaches producer imports which later transforms made unused.
 *
 * A framework may move the `style()` calls of a module to another module after Stillwind compiles
 * it. TanStack Router moves a route component to a `?tsr-split=component` copy, and the original
 * module keeps the automatic producer import. The import would put the route's rules in the
 * chunk that loads the original module, usually the entry. The copy compiles under the same
 * compiler identity and imports the same producer, so its chunk receives the rules.
 *
 * @param project - Project whose recorded producer inputs describe the generated class names.
 * @returns A transform for the last plugin position. It blanks the producer import of a module
 * whose code contains none of the module's class names and records the module in
 * `detachedProducers` of its environment. Modules without class names keep their import, because
 * their rules do not depend on class names in the code.
 */
export function producerUsageHooks(project: ViteProject): Pick<Plugin, "transform"> {
  return {
    transform: {
      order: "post",
      /**
       * Detaches the producer import of a module whose class names no longer occur in its code.
       *
       * @param code - Source after every other transform.
       * @param id - Full Vite identity of the module.
       * @returns Code with the import replaced by spaces of equal length, or `undefined` when the
       * import stays.
       */
      handler(code, id) {
        const name = this.environment?.name;
        const inputs = project.inputs(name);
        const input = inputs.get(copySourceId(id));
        if (!input?.producerImport || input.classes.length === 0) {
          return;
        }
        const pattern = new RegExp(
          `import\\s*(["'])${input.producerImport.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\1\\s*;?`,
        );
        const match = pattern.exec(code);
        if (!match || input.classes.some((className) => code.includes(className))) {
          return;
        }
        project.environment(name).detachedProducers.add(id);
        // Spaces keep every position, so the upstream source map stays valid.
        return {
          code:
            code.slice(0, match.index) +
            match[0].replace(/[^\n]/g, " ") +
            code.slice(match.index + match[0].length),
          map: null,
        };
      },
    },
  };
}
