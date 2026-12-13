import type { Plugin } from "vite";

import { buildHooks, type BuildOptions } from "./build.ts";
import { developmentHooks } from "./development.ts";
import { producerUsageHooks } from "./producer-usage.ts";
import {
  createViteProject,
  type EnvironmentOwner,
  type IntegrationConfig,
  type ViteProject,
} from "./project.ts";
import { isReactRouterExportScan } from "./react-router.ts";
import { transformHooks, type TransformOptions } from "./transform.ts";
import { virtualModuleHooks } from "./virtual-modules.ts";
import { attachVueHooks } from "./vue.ts";

export type { IntegrationConfig } from "./project.ts";

/**
 * Creates Vite plugins that share compiler state across development and production.
 *
 * @param config - File discovery, project selection, compiler overrides, and CSS emission mode.
 * @returns Plugins for compilation, development CSS delivery, and production emission. Use the
 * array as `plugins: [stillwind()]` to use the project's configuration file.
 */
export function stillwind(config: IntegrationConfig = {}): Plugin[] {
  return createVitePlugins(createViteProject(config));
}

/**
 * Creates the compiler, development, and build plugins around an existing project.
 *
 * @param project - Project shared by all returned plugins. Its settings are initialized by the
 * compiler plugin.
 * @param transform - Ordering and source selection required by a framework's transforms.
 * @param build - Production output settings required by the framework.
 * @returns Plugins in compiler, development, build, and producer-usage order. Development
 * applies only to `serve`, and build and producer usage apply only to `build`.
 */
export function createVitePlugins(
  project: ViteProject,
  transform: TransformOptions = {},
  build: BuildOptions = {},
): Plugin[] {
  const servers = new Map<ViteProject, Set<EnvironmentOwner>>();
  return [
    {
      name: "stillwind:compiler",
      enforce: "pre",
      /**
       * Initializes the project owned by this configuration and composes Vue source maps.
       *
       * @param config - Resolved Vite configuration whose plugin chain includes Stillwind.
       * @returns Completion of project configuration.
       * @throws If configuration discovery or evaluation fails.
       */
      async configResolved(config) {
        if (isReactRouterExportScan(config)) {
          return;
        }
        await project.forConfig(config).configure(config);
        attachVueHooks(config.plugins, project);
      },
      /**
       * Defers watch registration until the server's plugin setup succeeds.
       *
       * @param server - Server whose configuration owns the project.
       * @returns A post hook that attaches watches and records the server's environments.
       */
      configureServer(server) {
        if (isReactRouterExportScan(server.config)) {
          return;
        }
        const generation = project.forConfig(server.config);
        return () => {
          generation.attachServer(server);
          servers.set(generation, new Set(Object.values(server.environments)));
          server.httpServer?.once("close", generation.closeTypeFacts);
        };
      },
      /**
       * Creates compiler hooks while Vite resolves plugins for an environment.
       *
       * @param environment - Descriptor supplied during plugin resolution. Runtime hooks receive
       * their owning instance as this.environment.
       * @returns Hooks that initialize and close the compiler state owned by this.environment.
       */
      applyToEnvironment(environment) {
        if (isReactRouterExportScan(environment.getTopLevelConfig())) {
          return false;
        }
        const generation = project.forConfig(environment.getTopLevelConfig());
        return compilerPlugin(generation, transform, (owner) => {
          servers.get(generation)?.delete(owner);
        });
      },
      /**
       * Releases projects after all environments owned by their server have closed.
       */
      closeServer() {
        for (const [generation, remaining] of servers) {
          if (remaining.size === 0) {
            generation.close();
            servers.delete(generation);
          }
        }
      },
    },
    {
      name: "stillwind:development",
      enforce: "pre",
      apply: "serve",
      configureServer(server) {
        if (isReactRouterExportScan(server.config)) {
          return;
        }
        const hook = developmentHooks(project.forConfig(server.config)).configureServer;
        if (typeof hook === "function") {
          return hook.call(this, server);
        }
      },
      applyToEnvironment(environment) {
        if (isReactRouterExportScan(environment.getTopLevelConfig())) {
          return false;
        }
        const { hotUpdate, watchChange } = developmentHooks(
          project.forConfig(environment.getTopLevelConfig()),
        );
        return {
          name: "stillwind:development",
          // Each environment compiles its own producers before Vite invalidates their modules.
          perEnvironmentWatchChangeDuringDev: true,
          watchChange,
          hotUpdate:
            transform.originalSource && typeof hotUpdate === "function"
              ? {
                  order: "pre",
                  handler: hotUpdate,
                }
              : hotUpdate,
        };
      },
    },
    {
      name: "stillwind:build",
      enforce: "pre",
      apply: "build",
      applyToEnvironment(environment) {
        return {
          name: "stillwind:build",
          ...buildHooks(project.forConfig(environment.getTopLevelConfig()), build),
        };
      },
    },
    {
      name: "stillwind:producer-usage",
      enforce: "post",
      apply: "build",
      applyToEnvironment(environment) {
        return {
          name: "stillwind:producer-usage",
          ...producerUsageHooks(project.forConfig(environment.getTopLevelConfig())),
        };
      },
    },
  ];
}

/**
 * Creates the plugin that owns project configuration, source compilation, and compiler lifetime.
 *
 * @param project - Project whose environments are initialized at build start and closed at bundle
 * close.
 * @param closed - Records which Vite instance has released its state.
 * @returns A plugin with `enforce: "pre"` that installs virtual modules and source transforms.
 */
function compilerPlugin(
  project: ViteProject,
  transform: TransformOptions,
  closed: (environment: EnvironmentOwner) => void,
): Plugin {
  const virtualModules = virtualModuleHooks(project);

  return {
    name: "stillwind:compiler",
    enforce: "pre",
    perEnvironmentStartEndDuringDev: true,
    perEnvironmentWatchChangeDuringDev: true,
    /**
     * Delegates generated-reference resolution using the current environment's hook context.
     *
     * @param id - Requested module identity.
     * @param importer - Importing resolver identity, when available.
     * @param options - Vite resolution options forwarded unchanged.
     * @returns The virtual resolver's result, or undefined if it has no callable hook.
     */
    resolveId(id, importer, options) {
      if (typeof virtualModules.resolveId === "function") {
        return virtualModules.resolveId.call(this, id, importer, options);
      }
    },
    /**
     * Delegates generated-module loading through the current environment's registry.
     *
     * @param id - Resolved module identity.
     * @param options - Vite load options forwarded unchanged.
     * @returns The virtual loader's result, or undefined when no callable hook is available.
     */
    load(id, options) {
      if (typeof virtualModules.load === "function") {
        return virtualModules.load.call(this, id, options);
      }
    },
    ...transformHooks(project, virtualModules, transform),
    /**
     * Refreshes configuration, registers its watches, and starts the current compiler environment.
     *
     * While the dependency scan of a development environment is running, the hook returns before
     * the design system has loaded. Later operations of the environment wait for the load, and
     * they report a failed load again.
     *
     * @returns Completion of configuration refresh, and of environment initialization unless a
     * dependency scan is running.
     * @throws If configuration refresh fails, or if environment startup fails while no
     * dependency scan is running.
     */
    async buildStart() {
      await project.refreshConfiguration();
      for (const file of project.configurationFiles) {
        this.addWatchFile(file);
      }
      const started = project.environment(this.environment).start(this);
      const environment = this.environment;
      if ("depsOptimizer" in environment && environment.depsOptimizer?.scanProcessing) {
        // Vite starts the dependency scan of a server environment, such as SvelteKit's `ssr`,
        // before this hook, and the first resolution of the scan waits for this hook. Resolving a
        // bare CSS import such as `@import "stillwind"` waits for the scan, so waiting for the
        // design system here would block every request of the environment.
        started.catch(() => {});
        return;
      }
      await started;
    },
    /**
     * Releases this environment's state when its plugin container closes.
     */
    closeBundle() {
      project.closeEnvironment(this.environment);
      closed(this.environment);
    },
  };
}
