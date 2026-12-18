import { existsSync } from "node:fs";

import { API } from "tsrs/sync";

import type { TypeFactSource } from "../backend.ts";
import type { TypeFactsEnvironment, TypeFactsInputs } from "../tsrs/project.ts";
import { TsrsFactsService, type AssetRecord, type TypeFact } from "../tsrs/service.ts";
import { normalize } from "./environment.ts";
import { withHiddenSpawnWindows } from "./hidden-spawn.ts";

/**
 * Collects declaration facts with a reusable tsrs checker process. Files outside the captured
 * overlay come from the real filesystem. Close the service after pending queries finish.
 */
export class TypeScriptFactsService extends TsrsFactsService {
  /**
   * Creates a service and starts its checker process without opening a snapshot.
   *
   * @param environment - Fixed project root and TypeScript settings.
   * @throws If the checker process cannot start.
   */
  constructor(environment: TypeFactsEnvironment) {
    super({
      root: environment.root,
      project: environment.project,
      listsOverlay: false,
      normalize,
      exists: (fileName) => existsSync(fileName),
      start: (fs) =>
        withHiddenSpawnWindows(
          () =>
            new API({
              cwd: environment.root,
              collectTiming: true,
              fs,
            }),
        ),
    });
  }
}

/**
 * Collects facts with a temporary checker service and closes it afterward.
 *
 * @param sources - Prepared sources and their original-byte semantic probes.
 * @param assetsByModuleId - Native declarations keyed by compiler module identity.
 * @param environment - Fixed filesystem root and TypeScript settings for the temporary checker.
 * @param inputs - File replacements and declarations required by this collection.
 * @returns Facts keyed by compiler module identity. The temporary checker is closed before returning.
 * @throws If service startup, fact collection, or cleanup fails.
 */
export function collectTypeScriptFacts(
  sources: readonly TypeFactSource[],
  assetsByModuleId: ReadonlyMap<string, readonly AssetRecord[]>,
  environment: TypeFactsEnvironment,
  inputs: TypeFactsInputs = {},
): Map<string, TypeFact[]> {
  const service = new TypeScriptFactsService(environment);
  try {
    return service.collect(sources, assetsByModuleId, inputs);
  } finally {
    service.close();
  }
}
