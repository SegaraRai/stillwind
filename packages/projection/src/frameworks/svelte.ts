import { parse, type AST } from "svelte/compiler";
import {
  createTsgoFacade,
  svelte2tsx,
  type SvelteCompiledToTsx,
  type TsgoFacade,
} from "svelte2tsx/tsgo";

import { originalRange, PreparationError, type ScriptRegion } from "../preparation.ts";
import type { SourceProjection } from "../protocol.ts";
import { converterIdentity, sourceMapV3, sourceRegions } from "./common.ts";
import { typescriptDirectory } from "./typescript.ts";

/** TypeScript 7 facade that all conversions share, created on the first conversion. */
let facade: Promise<TsgoFacade> | undefined;
/** Converter identity cached across conversions. */
let cachedConverter: SourceProjection["converter"] | undefined;

/**
 * Converts a Svelte component to TypeScript and records the original scopes for compiler edits.
 *
 * @param source - Complete original Svelte component text.
 * @param filename - Component filename passed to the parser and converter for diagnostics and maps.
 * @returns Generated TypeScript and its version 3 map. The instance realm inherits module imports
 * when both scripts exist. Template edits use the instance realm, or the module realm when only
 * that script exists. Components without either script have no editable template ranges.
 * @throws {PreparationError} If the compiler reports a recognized syntax error, script coordinates
 * are missing or invalid, or the projection map cannot be used.
 * @throws If converter metadata cannot be loaded, TypeScript 7 cannot start, or conversion
 * otherwise fails.
 */
export async function convert(source: string, filename: string): Promise<SourceProjection> {
  const options = {
    isTsFile: true,
    emitOnTemplateError: false,
  } as const;
  const converter = (cachedConverter ??= converterIdentity("svelte2tsx", {
    ...options,
    svelte: converterIdentity("svelte", {}).version,
    typescript: converterIdentity("tsrs", {}).version,
  }));

  let ast: AST.Root;
  let result: SvelteCompiledToTsx;
  try {
    ast = parse(source, {
      modern: true,
      filename,
    });
    facade ??= createTsgoFacade({
      typescript: typescriptDirectory,
    }).catch((error: unknown) => {
      facade = undefined;
      throw error;
    });
    const typescript = await facade;
    result = await svelte2tsx(source, {
      ...options,
      filename,
      typescript,
    });
  } catch (error) {
    if (!(error instanceof Error) || error.name !== "CompileError" || !("code" in error)) {
      throw error;
    }
    const diagnostic = error as Error & {
      /** First character identified by the compiler, when a location is available. */
      start?: {
        /** Inclusive UTF-16 offset in the original component. */
        character: number;
      };
      /** Boundary after the characters identified by the compiler, when available. */
      end?: {
        /** Exclusive UTF-16 offset in the original component. */
        character: number;
      };
    };
    throw new PreparationError(
      {
        kind: "syntax",
        detail: error.message,
      },
      converter,
      originalRange(source, diagnostic.start?.character, diagnostic.end?.character),
    );
  }

  const scripts: ScriptRegion[] = [];
  for (const [id, script] of [
    [0, ast.module],
    [1, ast.instance],
  ] as const) {
    if (!script) {
      continue;
    }

    const start = "start" in script.content ? script.content.start : undefined;
    const end = "end" in script.content ? script.content.end : undefined;
    if (typeof start !== "number" || typeof end !== "number") {
      throw new PreparationError(
        {
          kind: "projection",
          detail: "Svelte script has no source coordinates",
        },
        converter,
      );
    }

    scripts.push({
      id,
      start,
      end,
      ...(id === 1 && ast.module ? { parent: 0 } : {}),
    });
  }

  return {
    syntax: {
      language: "ts",
      moduleKind: "module",
    },
    code: result.code,
    map: sourceMapV3(result.map, converter),
    converter,
    importRealms: scripts,
    editableRegions: sourceRegions(
      source,
      scripts,
      ast.instance ? 1 : ast.module ? 0 : undefined,
      converter,
    ),
  };
}
