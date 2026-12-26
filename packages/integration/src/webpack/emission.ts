import type { BuildConfig } from "@stillwind/config";
import type { ResolvedIntegrationConfig } from "@stillwind/config/node";
import type { CssUpstreamMap } from "@stillwind/host";

import { compilationStyles } from "./compilation-styles.ts";
import { createCompilationHost, type ResolverHost } from "./host.ts";
import { useProject, type ProjectCompiler } from "./project.ts";

/**
 * A producer and its captured dependencies stored in bundler metadata for CSS reconstruction.
 */
export interface ProducerInput {
  /** Source text received by the producer loader, before Stillwind compilation. */
  source: string;
  /** Producer identity. Query-qualified script dependencies retain their query suffix. */
  id: string;
  /** Absolute project root against which compiler module identities are resolved. */
  root: string;
  /** Compiler configuration shared by every producer in this compilation. */
  config: BuildConfig;
  /**
   * Whether this producer is excluded from automatic document CSS and supplies explicit CSS values.
   */
  manual: boolean;
  /** Map from loader input back to the original source, used when composing final CSS maps. */
  upstream?: CssUpstreamMap | undefined;
  /**
   * Transformed dependencies captured through the loader chain. Cached metadata retains them for
   * reconstruction.
   */
  dependencies?:
    | {
        /** Complete resolver identity, including the query that selected the transformed dependency. */
        id: string;
        /** Source produced by the loaders that ran before Stillwind. */
        source: string;
        /**
         * Map from the captured source back to its original source, when the preceding loaders supplied
         * one.
         */
        upstream?: CssUpstreamMap | undefined;
      }[]
    | undefined;
}

/**
 * Stores a producer in module build metadata so cached modules can participate in CSS
 * reconstruction.
 *
 * @param context - Loader context for a module in a compilation registered by `StillwindPlugin`.
 * @param input - Producer source, compiler configuration, and captured dependency sources.
 * @throws If the compilation has no registered emission hook or the loader context has no module.
 */
export function recordProducer<Module extends EmissionModule>(
  context: EmissionContext<Module>,
  input: ProducerInput,
): void {
  requireEmission(context);
  if (!context._module) {
    throw new Error(incompleteGraphMessage);
  }
  context._module.buildInfo ??= {};
  context._module.buildInfo.stillwind = input;
}

/**
 * Bundler module metadata used to recover cached producer inputs and identify the shared document
 * CSS carrier.
 */
export interface EmissionModule {
  /** Resource path and query used to identify the shared document CSS carrier. */
  resource?: string | undefined;
  /** Build metadata retained by the bundler when a module is reused from cache. */
  buildInfo?:
    | {
        /** Producer input reconstructed after the compilation graph is complete. */
        stillwind?: ProducerInput | undefined;
        /** Build fields owned by the bundler or other plugins, retained without interpretation. */
        [key: string]: unknown;
      }
    | undefined;
}

/**
 * Compilation operations required to collect producers and rebuild document CSS carriers.
 */
export interface EmissionCompilation<Module extends EmissionModule = EmissionModule> {
  /** Parent compilation used by CSS extraction loaders that run a child compiler. */
  compiler?:
    | {
        parentCompilation?: EmissionCompilation<Module> | undefined;
      }
    | undefined;
  /** Settings evaluated by StillwindPlugin before the build run, reused by producer loaders. */
  __stillwindConfiguration?: ResolvedIntegrationConfig | undefined;
  /** Missing configuration candidates whose creation must trigger a watch rebuild. */
  missingDependencies: {
    /**
     * Registers a missing path so its creation invalidates this compilation.
     *
     * @param id - Absolute missing configuration candidate.
     * @returns The bundler collection's insertion result, which Stillwind ignores.
     */
    add(id: string): unknown;
  };
  /** Cached and newly built modules. The graph is complete when `finishMake` runs. */
  modules: Iterable<Module>;
  /** Files whose changes invalidate reconstructed CSS. */
  fileDependencies: {
    /**
     * Adds a compiler or source file to watch tracking.
     *
     * @param id - Absolute dependency path.
     * @returns The bundler collection's insertion result, which Stillwind ignores.
     */
    add(id: string): unknown;
  };
  /** Directories whose entry additions and removals invalidate reconstructed CSS. */
  contextDependencies: {
    /**
     * Adds a directory that a plugin lists to watch tracking.
     *
     * @param id - Absolute directory path.
     * @returns The bundler collection's insertion result, which Stillwind ignores.
     */
    add(id: string): unknown;
  };
  /** Bundler warning collection receiving compiler lint and rejected-name messages. */
  warnings: {
    /**
     * Appends a warning without failing reconstruction.
     *
     * @param error - Warning represented as an Error instance.
     * @returns The collection's append result, which Stillwind ignores.
     */
    push(error: Error): unknown;
  };
  /**
   * Reruns a document carrier after reconstructed CSS has been stored on the compilation.
   *
   * @param module - Carrier from the completed module graph.
   * @param callback - Completion handler receiving an error when rebuilding fails.
   */
  rebuildModule(module: Module, callback: (error?: Error | null) => void): void;
  /**
   * Reconstructed document CSS, optionally including an inline source map. Undefined before
   * reconstruction.
   */
  __stillwindCss?: string | undefined;
}

/**
 * Bundler context used to register emission and attach producer metadata to the current
 * compilation.
 */
export interface EmissionContext<
  Module extends EmissionModule = EmissionModule,
> extends ResolverHost {
  /** Current compilation, required when recording producers or installing document CSS reconstruction. */
  _compilation?: EmissionCompilation<Module> | undefined;
  /** Compiler whose shared project document CSS reconstruction uses with the producer loaders. */
  _compiler?: ProjectCompiler | undefined;
  /** Current bundler module whose buildInfo retains producer metadata. */
  _module?: Module | undefined;
  /**
   * Bundler mode forwarded to CSS reconstruction. Only `development` selects development
   * compilation.
   */
  mode?: string | undefined;
}

/**
 * Registers CSS reconstruction for a compilation, which `reconstructDocumentCss` later runs.
 *
 * Registration is idempotent for a compilation. Reconstruction collects cached and newly built
 * producers, stores document CSS, and rebuilds each carrier through the host CSS pipeline.
 *
 * @param context - Context with a compilation, filesystem, and resolver. Register it before
 * producer loaders run.
 * @throws If the context has no compilation with a module graph.
 */
export function installEmission<Module extends EmissionModule>(
  context: EmissionContext<Module>,
): void {
  const compilation = requireCompilation(context);
  if (reconstructions.has(compilation)) {
    return;
  }
  const io = createCompilationHost(context);
  reconstructions.set(compilation, async () => {
    const completed = [...compilation.modules];
    const producers = completed
      .map((module) => module.buildInfo?.stillwind)
      .filter((input): input is ProducerInput => Boolean(input));
    const carriers = completed.filter((module) =>
      module.resource?.includes("stillwind-webpack.css?stillwind-document"),
    );
    if (!carriers.length || !producers.length) {
      return;
    }
    const { config, root } = producers[0];
    const project = await useProject(
      {
        _compiler: context._compiler,
        _compilation: compilation,
        addDependency: (id) => compilation.fileDependencies.add(id),
        addMissingDependency: (id) => compilation.missingDependencies.add(id),
        addContextDependency: (id) => compilation.contextDependencies.add(id),
      },
      compilation.__stillwindConfiguration?.scope,
      config,
      root,
      context.mode === "development" ? "development" : "release",
      io,
    );
    try {
      compilation.__stillwindCss = await compilationStyles(
        producers,
        io,
        project.value,
        (id) => {
          compilation.fileDependencies.add(id);
        },
        (message) => {
          compilation.warnings.push(new Error(message));
        },
      );
    } finally {
      project.done();
    }
    for (const carrier of carriers) {
      await new Promise<void>((resolve, reject) =>
        compilation.rebuildModule(carrier, (error) => (error ? reject(error) : resolve())),
      );
    }
  });
}

/**
 * Rebuilds the document CSS carriers of a compilation registered by `installEmission`.
 *
 * Call it from the compiler's `finishMake` hook. Rspack rejects `rebuildModule()` in
 * `finishModules` and later hooks.
 *
 * @param compilation - Compilation whose module graph is complete. Unregistered compilations,
 * such as child compilations, are ignored.
 * @returns Completion after every carrier has been rebuilt.
 * @throws If configuration, CSS reconstruction, or a carrier rebuild fails.
 */
export async function reconstructDocumentCss(compilation: object): Promise<void> {
  await reconstructions.get(compilation)?.();
}

/**
 * Reconstruction operations of registered compilations. Membership is required before automatic
 * loaders record producers.
 */
const reconstructions = new WeakMap<object, () => Promise<void>>();

const incompleteGraphMessage =
  "Automatic Stillwind CSS requires new StillwindPlugin(config) before compilation begins";

/**
 * Obtains the compilation operations needed to reconstruct document CSS.
 *
 * @param context - Bundler context that must expose a compilation module graph.
 * @returns The compilation attached to the context.
 * @throws If the context cannot supply a completed compilation graph.
 */
function requireCompilation<Module extends EmissionModule>(
  context: EmissionContext<Module>,
): EmissionCompilation<Module> {
  const compilation = context._compilation;
  if (!compilation?.modules) {
    throw new Error(incompleteGraphMessage);
  }
  return compilation;
}

/**
 * Rejects automatic CSS requests when the compilation has no registered emission hook.
 *
 * @param context - Loader context associated with a compilation registered by `StillwindPlugin`.
 * @returns The nearest registered compilation holding reconstructed document CSS.
 * @throws If the compilation is missing or its emission hook has not been registered.
 */
export function requireEmission<Module extends EmissionModule>(
  context: EmissionContext<Module>,
): EmissionCompilation<Module> {
  let compilation = requireCompilation(context);
  while (!reconstructions.has(compilation)) {
    const parent = compilation.compiler?.parentCompilation;
    if (!parent) {
      throw new Error(incompleteGraphMessage);
    }
    compilation = parent;
  }
  return compilation;
}
