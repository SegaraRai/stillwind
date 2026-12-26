import process from "node:process";
import { fileURLToPath } from "node:url";

import type { SerializableInlineConfig } from "@stillwind/config";

import type { NodeLoaderOptions } from "./node-loader.ts";
import type { TurbopackLoaderOptions } from "./project.ts";

/**
 * Serializable inline settings and entry selection for standalone Turbopack rules.
 * Naming callbacks can be supplied by stillwind.config.*, which each loader evaluates.
 */
export interface IntegrationConfig extends SerializableInlineConfig {
  /**
   * Nonempty list of entry paths, absolute or relative to the resolved project root.
   * Globs are not expanded.
   */
  entries: string[];
  /** Defaults to development when NODE_ENV is development, otherwise release. */
  mode?: "development" | "release" | undefined;
}

/**
 * Host rule that maps source files or the shared stylesheet carrier to Stillwind
 * loaders.
 */
export interface TurbopackRule {
  /**
   * Limits the producer rule to application modules rather than foreign package
   * modules.
   */
  condition?: {
    /** Turbopack condition excluding modules classified as foreign packages. */
    not: "foreign";
  };
  /** Loader chain in bundler rule order, using shared captured options. */
  loaders: {
    /** Absolute path to an installed Stillwind loader. */
    loader: string;
    /** Serializable settings forwarded to the isolated loader invocation. */
    options: NodeLoaderOptions;
  }[];
  /** Forces the stylesheet carrier's output to be processed as CSS. */
  as?: string;
}

/**
 * Creates producer and shared stylesheet rules for a host's turbopack.rules
 * configuration.
 *
 * @param config - Entry paths, optional mode, configuration file selection, and
 * serializable compiler overrides. File evaluation occurs in loaders after the bundler
 * starts.
 * @returns Rules with independent Stillwind loaders. The host supplies its CSS output
 * pipeline.
 * @throws If entries is empty or contains blank paths, inline naming callbacks are
 * supplied, or installed loader paths cannot be resolved.
 */
export function stillwindRules(config: IntegrationConfig): Record<string, TurbopackRule> {
  if (
    !Array.isArray(config.entries) ||
    !config.entries.length ||
    config.entries.some((entry) => typeof entry !== "string" || !entry.trim())
  ) {
    throw new Error("Stillwind Turbopack requires a non-empty list of application entry files");
  }
  const { entries, mode, ...compiler } = config;
  return createRules(createLoaderOptions(compiler, entries, mode));
}

/**
 * Prepares serializable settings for isolated loader workers.
 *
 * @param compiler - Discovery settings and inline overrides. Naming callbacks must be
 * defined in the configuration file, since loader transport cannot serialize inline
 * functions.
 * @param entries - Entry paths copied into the loader options. Next can supply an empty
 * list and discover routes later. Paths are resolved after the loader evaluates the
 * project root.
 * @param mode - Compilation mode. Omission uses development only when NODE_ENV is
 * development.
 * @returns Loader options with copied compiler settings and entries. The bundler root
 * supplies the application directory for discovery.
 * @throws If compiler supplies inline naming callbacks or values that cannot be cloned.
 */
export function createLoaderOptions(
  compiler: SerializableInlineConfig,
  entries: string[],
  mode?: string,
): TurbopackLoaderOptions {
  if ("naming" in compiler && compiler.naming) {
    throw new Error(
      "Turbopack loader options must be serializable; naming callbacks are not supported",
    );
  }

  return {
    // Next rejects loader options that differ from their JSON form, such as a setting with an
    // explicit undefined value. `structuredClone` first rejects functions, which JSON omits.
    compiler: JSON.parse(
      JSON.stringify(structuredClone(compiler)),
    ) as TurbopackLoaderOptions["compiler"],
    root: ".",
    entries: [...entries],
    mode: mode ?? (process.env.NODE_ENV === "development" ? "development" : "release"),
  };
}

/**
 * Locates a built loader beside the installed Turbopack entrypoint.
 *
 * @param file - Filename relative to that entrypoint, such as loader.js or css-loader.js.
 * @returns The absolute filesystem path. Existence of the selected file is not checked.
 * @throws If the installed Turbopack entrypoint cannot be resolved.
 */
export function loaderPath(file: string): string {
  return fileURLToPath(
    new URL(`./${file}`, import.meta.resolve("@stillwind/integration/turbopack")),
  );
}

/**
 * Creates source and stylesheet carrier rules from captured loader options.
 *
 * @param options - Serializable settings retained by both rules without copying.
 * @param cssLoader - Absolute stylesheet loader path. Next supplies its route-discovery
 * wrapper. Omission selects the standalone Turbopack stylesheet loader.
 * @returns Rules keyed by source and carrier filename patterns. Configuration is not
 * evaluated here.
 * @throws If an installed loader path cannot be resolved.
 */
export function createRules(
  options: TurbopackLoaderOptions,
  cssLoader = loaderPath("css-loader.js"),
): Record<string, TurbopackRule> {
  return {
    "*.{js,jsx,ts,tsx,mjs,cjs}": {
      condition: {
        not: "foreign",
      },
      loaders: [
        {
          loader: loaderPath("node-loader.js"),
          options: {
            ...options,
            implementation: loaderPath("loader.js"),
          },
        },
      ],
    },
    "stillwind-turbopack.css": {
      loaders: [
        {
          loader: loaderPath("node-loader.js"),
          options: {
            ...options,
            implementation: cssLoader,
          },
        },
      ],
      as: "*.css",
    },
  };
}
