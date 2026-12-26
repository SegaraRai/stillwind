import type { NativeAssetRecord, NativeTypeFact } from "@stillwind/native";
import * as path from "pathe";
import { serverFS, type FileSystemCallbacks } from "tsrs/fs";
import { API } from "tsrs/sync";
import type { SyncTransport } from "tsrs/sync/transport";

import type {
  AvailableFacts,
  SemanticInputs,
  TypeFactsBackend,
  TypeFactSource,
} from "../backend.ts";
import type { CheckerHost } from "../tsrs/checker.ts";
import type { TypeFactsInputs, TypeScriptProject } from "../tsrs/project.ts";
import { TsrsFactsService } from "../tsrs/service.ts";

/**
 * Loads the TypeScript 7 WebAssembly reactor, the `lib/tsc.wasm` file of
 * `@typescript/typescript-wasip1-wasm`. The reactor must come from the TypeScript version that the
 * installed `tsrs` package follows. The service runs it with the `typescript/wasm` module of the
 * installed `typescript` package, which must have the same version.
 *
 * @returns The compiled module. The service instantiates it once and keeps the instance.
 */
export type TypeScriptLoader = () => WebAssembly.Module | PromiseLike<WebAssembly.Module>;

/**
 * Supplies complete virtual files and TypeScript settings for a browser checker.
 */
export interface BrowserCheckerOptions {
  /** Absolute virtual project path. Paths use forward slashes. */
  root: string;
  /**
   * Files include package metadata, declarations, and source documents. The reactor contains the
   * TypeScript standard libraries. The service reads the map again before each query, so callers
   * may change it between queries.
   */
  files: ReadonlyMap<string, string>;
  /** Selected virtual tsconfig path. False uses isolated defaults. */
  tsconfig?: string | false | undefined;
  /**
   * Loads the TypeScript reactor when the first query starts. Omission loads it from the
   * `@typescript/typescript-wasip1-wasm` package, which must then be installed. Type facts also
   * require the `typescript` package of the same version.
   */
  typescript?: TypeScriptLoader | undefined;
}

/** Compiled reactor shared by services that use the default loader. */
let defaultModule: Promise<WebAssembly.Module> | undefined;

/**
 * Loads the reactor of the installed `@typescript/typescript-wasip1-wasm` package once.
 *
 * @returns The compiled module. A failed load is not cached.
 * @throws If the package is missing, or reading or compiling the module fails.
 */
function loadTypeScript(): Promise<WebAssembly.Module> {
  if (!defaultModule) {
    const pending = (async () => {
      const { wasmURL } = await import("@typescript/typescript-wasip1-wasm");
      if (wasmURL.protocol === "file:") {
        // A static import of `node:fs` would break browser bundles of this module.
        const fs = globalThis.process?.getBuiltinModule?.("node:fs");
        if (!fs) {
          throw new Error(`Cannot read the TypeScript reactor at ${wasmURL.href}`);
        }
        return WebAssembly.compile(await fs.promises.readFile(wasmURL));
      }
      return WebAssembly.compileStreaming(fetch(wasmURL));
    })();
    defaultModule = pending;
    pending.catch(() => {
      if (defaultModule === pending) {
        defaultModule = undefined;
      }
    });
  }
  return defaultModule;
}

/**
 * Replaces the tsrs filesystem sentinels in callback results with those of the `typescript`
 * package. Each package creates its own sentinel symbols, so a transport from `typescript/wasm`
 * would treat a tsrs `serverFS.useOS` result as file content.
 *
 * @param fs - Callbacks that return tsrs sentinels.
 * @param sentinels - Map from each tsrs sentinel to the matching `typescript` sentinel.
 * @returns Callbacks with the same results, except that mapped sentinels are replaced.
 */
function translateSentinels(
  fs: FileSystemCallbacks,
  sentinels: ReadonlyMap<unknown, unknown>,
): FileSystemCallbacks {
  const translate = (value: unknown) => (sentinels.has(value) ? sentinels.get(value) : value);
  return Object.fromEntries(
    Object.entries(fs).map(([name, callback]) => [
      name,
      typeof callback === "function"
        ? (...args: unknown[]) => translate((callback as (...args: unknown[]) => unknown)(...args))
        : translate(callback),
    ]),
  ) as unknown as FileSystemCallbacks;
}

/**
 * Answers declaration probes with the TypeScript 7 checker running as a WebAssembly reactor over
 * virtual files. It uses the same checker queries as the Node service. Close the service after
 * pending queries finish.
 */
export class BrowserTypeFactsService implements TypeFactsBackend {
  /** Virtual files, settings, and reactor loader fixed for this service. */
  readonly #options: BrowserCheckerOptions;

  /** Started checker service, or the pending start. Cleared when a start fails. */
  #service?: Promise<TsrsFactsService> | undefined;

  /** Checker service after its start completed. */
  #started?: TsrsFactsService | undefined;

  /** Prevents further queries after cleanup. */
  #closed = false;

  /** Project inputs retained until {@link setProjectSources} replaces them. */
  #installed?:
    | {
        sources: readonly TypeFactSource[];
        assets: ReadonlyMap<string, readonly NativeAssetRecord[]>;
        inputs: SemanticInputs;
      }
    | undefined;

  /** Overlay installed in the checker service, compared with the virtual files before queries. */
  #installedFiles?: ReadonlyMap<string, string> | undefined;

  /**
   * Creates a service without loading the reactor or its sources.
   *
   * @param options - Virtual files, fixed TypeScript settings, and the reactor loader.
   */
  constructor(options: BrowserCheckerOptions) {
    this.#options = options;
  }

  /**
   * Keeps project inputs for later queries.
   *
   * @param sources - Prepared project sources, retained by reference until replaced.
   * @param assets - Declarations grouped by compiler module ID, retained with the sources.
   * @param inputs - File overlays and ambient declarations. Omission supplies no extra files.
   * Do not mutate these inputs while they are installed. Queries select their own probes and sources.
   */
  setProjectSources(
    sources: readonly TypeFactSource[],
    assets: ReadonlyMap<string, readonly NativeAssetRecord[]>,
    inputs: SemanticInputs = {},
  ): void {
    this.#installed = {
      sources,
      assets,
      inputs,
    };
    this.#installedFiles = undefined;
  }

  /**
   * Describes the exports of an installed source as consumers read them through facts.
   *
   * @param resolverId - Resolver identity of a source passed to {@link setProjectSources}.
   * @returns The description of the checker service, or undefined before the first query has
   * started the reactor.
   */
  exportInterface(resolverId: string): string | undefined {
    if (this.#closed || !this.#started) {
      return undefined;
    }
    this.#sync(this.#started);
    return this.#started.exportInterface(resolverId);
  }

  /**
   * Collects finite declaration candidates and rejects unavailable required queries.
   *
   * @param sources - Prepared sources with probes in original UTF-8 coordinates.
   * @param assets - Declaration records grouped by compiler module identity.
   * @param inputs - Overlays and ambient declarations over the virtual files. Omission supplies none.
   * An installed project uses the inputs supplied by {@link setProjectSources}.
   * @returns Facts keyed by compiler identity, as the Node service returns them.
   * @throws If the service is closed, the reactor cannot start, preparation fails, or checker
   * contracts cannot be verified.
   */
  async collect(
    sources: readonly TypeFactSource[],
    assets: ReadonlyMap<string, readonly NativeAssetRecord[]>,
    inputs?: SemanticInputs,
  ): Promise<Map<string, NativeTypeFact[]>> {
    return this.#run((service) => service.collect(sources, assets, this.#inputs(inputs)));
  }

  /**
   * Collects usable facts while retaining unavailable original ranges for analysis.
   *
   * @param sources - Prepared sources with original UTF-8 probes and checker correspondences.
   * @param assets - Declaration records grouped by compiler module identity.
   * @param inputs - Overlays and ambient declarations over the virtual files. Omission supplies none.
   * An installed project uses the inputs supplied by {@link setProjectSources}.
   * @returns Verified facts and unverified ranges without discarding other expressions' answers.
   * @throws If the service is closed, the reactor cannot start, preparation fails, or checker
   * results conflict for one original range.
   */
  async collectAvailable(
    sources: readonly TypeFactSource[],
    assets: ReadonlyMap<string, readonly NativeAssetRecord[]>,
    inputs?: SemanticInputs,
  ): Promise<AvailableFacts> {
    return this.#run((service) => service.collectAvailable(sources, assets, this.#inputs(inputs)));
  }

  /**
   * Resolves authored imports and exports from module symbols in the virtual checker.
   *
   * @param sources - Prepared sources whose checker buffers contain module requests.
   * @param assets - Declaration records used to prepare checker identities and helpers.
   * @param inputs - Overlays and ambient declarations over the virtual files. Omission supplies none.
   * An installed project uses the inputs supplied by {@link setProjectSources}.
   * @param onlySpecifiers - Authored specifiers to resolve, grouped by resolver identity. Omission
   * resolves every request.
   * @returns Maps from importing resolver identity to specifier and resolved identity. Unmatched
   * requests are omitted.
   * @throws If the service is closed, the reactor cannot start, or checker preparation fails.
   */
  async resolveModules(
    sources: readonly TypeFactSource[],
    assets: ReadonlyMap<string, readonly NativeAssetRecord[]>,
    inputs?: SemanticInputs,
    onlySpecifiers?: ReadonlyMap<string, ReadonlySet<string>>,
  ): Promise<Map<string, Map<string, string>>> {
    return this.#run((service) =>
      service.resolveModules(sources, assets, this.#inputs(inputs), onlySpecifiers),
    );
  }

  /**
   * Restarts the checker API so that it reads every file again. If the reactor instance was
   * poisoned by a previous trap, the next query instantiates a fresh reactor.
   */
  invalidate(): void {
    this.#installedFiles = undefined;
    if (!this.#closed && this.#started) {
      try {
        this.#started.invalidate();
      } catch {
        this.#resetReactor();
      }
    }
  }

  /**
   * Releases the checker. Subsequent queries reject.
   */
  close(): void {
    if (this.#closed) {
      return;
    }
    this.#closed = true;
    const started = this.#started;
    const pending = this.#service;
    this.#started = undefined;
    this.#service = undefined;
    this.#installed = undefined;
    this.#installedFiles = undefined;
    if (started) {
      started.close();
    } else {
      void pending?.then(
        (service) => service.close(),
        () => {},
      );
    }
  }

  /**
   * Runs one checker operation and retries once with a fresh WebAssembly instance if a poisoned
   * reactor rejects the call.
   *
   * @param action - Synchronous checker call against a ready service.
   * @returns The action's result.
   * @throws If the service is closed, a `TypeFactsError` occurs, or both attempts fail.
   */
  async #run<T>(action: (service: TsrsFactsService) => T): Promise<T> {
    const service = await this.#ready();
    try {
      return action(service);
    } catch (error) {
      if (this.#closed || (error instanceof Error && error.name === "TypeFactsError")) {
        throw error;
      }
      this.#resetReactor();
      return action(await this.#ready());
    }
  }

  /**
   * Drops the current checker service and reactor instance so the next `#ready()` instantiates a
   * clean WebAssembly reactor.
   */
  #resetReactor(): void {
    const started = this.#started;
    this.#started = undefined;
    this.#service = undefined;
    this.#installedFiles = undefined;
    try {
      started?.close();
    } catch {
      // A poisoned WASM reactor rejects release calls on close; discard it anyway.
    }
  }

  /**
   * Starts the checker service once and installs the current project inputs.
   *
   * @returns The started service with an overlay that matches the current virtual files.
   * @throws If the service is closed or the reactor cannot start.
   */
  async #ready(): Promise<TsrsFactsService> {
    if (this.#closed) {
      throw new Error("Browser checker is closed");
    }
    if (!this.#service) {
      const pending = this.#start();
      this.#service = pending;
      pending.catch(() => {
        if (this.#service === pending) {
          this.#service = undefined;
        }
      });
    }
    const service = await this.#service;
    if (this.#closed) {
      throw new Error("Browser checker is closed");
    }
    this.#sync(service);
    return service;
  }

  /**
   * Loads and instantiates the reactor, then creates a checker service over the virtual files.
   *
   * @returns A service whose API runs in the reactor.
   * @throws If the selected tsconfig does not exist, or loading or instantiating the reactor fails.
   */
  async #start(): Promise<TsrsFactsService> {
    const { root } = this.#options;
    const project = this.#project();
    const [module, { instantiateWasm, WasmTransport }, typescriptFS] = await Promise.all([
      (this.#options.typescript ?? loadTypeScript)(),
      // tsrs does not export its copy of this module. TypeScript publishes the same transport.
      import("typescript/wasm"),
      import("typescript/fs"),
    ]);
    const sentinels = new Map<unknown, unknown>([
      [serverFS.useOS, typescriptFS.serverFS.useOS],
      [serverFS.identity, typescriptFS.serverFS.identity],
      [serverFS.fakeStat, typescriptFS.serverFS.fakeStat],
      [serverFS.noop, typescriptFS.serverFS.noop],
      [serverFS.error, typescriptFS.serverFS.error],
    ]);
    const instance = await instantiateWasm(module, {
      stdout: () => {},
    });
    const host: CheckerHost = {
      root,
      project,
      // The reactor's own filesystem holds only the standard libraries, so listings below virtual
      // directories must come from the overlay.
      listsOverlay: true,
      normalize: (fileName) => fileName.replaceAll("\\", "/"),
      exists: () => false,
      start: (fs) =>
        new API({
          // The transport and the API come from different packages with the same protocol.
          transport: new WasmTransport({
            instance,
            cwd: root,
          }) as unknown as SyncTransport,
          fs: translateSentinels(fs, sentinels),
        }),
    };
    const service = new TsrsFactsService(host);
    this.#started = service;
    return service;
  }

  /**
   * Selects the TypeScript settings from the virtual files.
   *
   * @returns The selected or root tsconfig when it exists, or isolated defaults.
   * @throws If an explicitly selected tsconfig does not exist.
   */
  #project(): TypeScriptProject {
    const { root, files, tsconfig } = this.#options;
    const configPath = path.resolve(root, tsconfig || "tsconfig.json");
    if (tsconfig !== false && files.has(configPath)) {
      return {
        kind: "configured",
        configPath,
      };
    }
    if (typeof tsconfig === "string") {
      throw new Error(`TypeScript configuration does not exist: ${configPath}`);
    }
    return {
      kind: "isolated",
    };
  }

  /**
   * Places the virtual files under the overlays of one request.
   *
   * @param inputs - Request overlays and ambient declarations.
   * @returns Inputs whose overlay holds every virtual file, replaced by the request overlays.
   */
  #inputs(inputs: SemanticInputs = {}): TypeFactsInputs {
    if (!inputs.overlayFiles || inputs.overlayFiles === this.#options.files) {
      return {
        overlayFiles: this.#options.files,
        ambientDeclarations: inputs.ambientDeclarations,
      };
    }
    return {
      overlayFiles: new Map([...this.#options.files, ...inputs.overlayFiles]),
      ambientDeclarations: inputs.ambientDeclarations,
    };
  }

  /**
   * Installs the project inputs again when the virtual files changed since the last installation.
   *
   * @param service - Started checker service.
   */
  #sync(service: TsrsFactsService): void {
    if (!this.#installed) {
      return;
    }
    const inputs = this.#inputs(this.#installed.inputs);
    const files = inputs.overlayFiles!;
    const previous = this.#installedFiles;
    if (previous && previous.size === files.size) {
      let unchanged = true;
      for (const [id, text] of files) {
        if (previous.get(id) !== text) {
          unchanged = false;
          break;
        }
      }
      if (unchanged) {
        return;
      }
    }
    // Snapshot the file contents so later mutations to `this.#options.files` are detected.
    const snapshot = new Map(files);
    this.#installedFiles = snapshot;
    service.setProjectSources(this.#installed.sources, this.#installed.assets, {
      overlayFiles: snapshot,
      ambientDeclarations: inputs.ambientDeclarations,
    });
  }
}
