import type { NativeAssetRecord as AssetRecord } from "@stillwind/native";
import * as path from "pathe";
import type { Node, SourceFile } from "tsrs/ast";
import { isExpression } from "tsrs/ast/is";
import { serverFS, type FileSystemCallbacks, type FileSystemEntries } from "tsrs/fs";
import type { API, Checker, Diagnostic, Snapshot, Type } from "tsrs/sync";

import type { TypeFactSource } from "../backend.ts";
import type { TypePropertyCache } from "./decoder.ts";
import { visit } from "./facts.ts";
import {
  prepareProject,
  type CheckerSourceCache,
  type PreparedProject,
  type TypeFactsEnvironment,
  type TypeFactsInputs,
  type TypeScriptProject,
} from "./project.ts";

/**
 * Supplies the operations of a checker that depend on where the checker API runs: a Node child
 * process over the real filesystem, or a WebAssembly reactor over virtual files.
 */
export interface CheckerHost extends TypeFactsEnvironment {
  /**
   * True answers directory listings below overlay directories from the overlay alone. False passes
   * every listing to the server's filesystem, which then omits overlay files that do not exist there.
   */
  readonly listsOverlay: boolean;
  /**
   * Converts a checker filename to the key of the virtual overlay.
   *
   * @param fileName - Absolute filename from the checker or from prepared sources.
   * @returns The key under which the overlay stores the file. Equal files must produce equal keys.
   */
  normalize(fileName: string): string;
  /**
   * Tests whether the server's filesystem has a file outside the overlay.
   *
   * @param fileName - Normalized filename that enters or leaves the overlay.
   * @returns True reports the file as changed instead of created or deleted.
   */
  exists(fileName: string): boolean;
  /**
   * Starts a checker API.
   *
   * @param fs - Callbacks that read the overlay. Pass them to the API unchanged.
   * @returns A new API whose working directory is `root`.
   * @throws If the API cannot start.
   */
  start(fs: FileSystemCallbacks): API;
}

/**
 * Cumulative checker lifecycle and filesystem counters for one service. They include recovery
 * attempts and are not reset between collections.
 */
export interface TypeScriptFactsStats {
  /** Number of API construction attempts, including starts after invalidation or query failure. */
  starts: number;
  /**
   * Number of snapshot updates that returned a snapshot, including updates followed by a query
   * failure.
   */
  snapshots: number;
  /** Number of snapshot updates made while a previous snapshot was retained. */
  incrementalSnapshots: number;
  /** Number of recovery restarts attempted after a failure other than `TypeFactsError`. */
  restarts: number;
  /** Number of checker read callbacks answered with text from the virtual overlay. */
  overlayReads: number;
  /**
   * Number of checker read callbacks delegated to the filesystem because the overlay had no text. A
   * request does not imply a successful disk read.
   */
  diskReadRequests: number;
}

/**
 * Owns a checker API, its snapshots, and answers cached within each snapshot.
 * The analysis service serializes calls and closes the checker after pending work finishes.
 */
export class TsrsChecker {
  /** Property answers for the current snapshot. Cleared before replacing that snapshot. */
  readonly properties: TypePropertyCache = {
    named: new Map(),
    all: new Map(),
  };

  /** Types keyed by filename and AST range within the current snapshot. */
  readonly #queryTypes = new Map<string, Type | undefined>();

  /** Expression nodes in AST traversal order, keyed by checker filename. */
  readonly #queryNodes = new Map<string, Node[]>();

  /** Syntactic and semantic diagnostics for each checker file in the current snapshot. */
  readonly diagnostics = new Map<string, readonly Diagnostic[]>();

  /** Paths observed by disk reads and existence checks, including missing paths and overlay checks. */
  readonly dependencies = new Set<string>();

  /**
   * Live cumulative counters updated by this service. Consumers needing a stable report must copy
   * their values.
   */
  readonly stats: TypeScriptFactsStats = {
    starts: 0,
    snapshots: 0,
    incrementalSnapshots: 0,
    restarts: 0,
    overlayReads: 0,
    diskReadRequests: 0,
  };

  /** Environment that starts the API and answers reads outside the overlay. */
  readonly #host: CheckerHost;

  /** Copy of the selected TypeScript settings, fixed for this service's lifetime. */
  readonly #project: TypeScriptProject;

  /**
   * Absolute filename of the in-memory `.stillwind-tsconfig.json`. The service does not write it to
   * disk.
   */
  readonly #shadowTsconfigPath: string;

  /** Active checker API instance, replaced after a recoverable collection failure. */
  #api: API;

  /**
   * Latest retained checker snapshot, also retained after query failures until the next update,
   * restart, or close.
   */
  #snapshot: Snapshot | undefined;

  /**
   * Current normalized filename overlay read dynamically by the checker API filesystem callbacks.
   */
  #virtualFiles = new Map<string, string>();
  /** Direct files and subdirectories for each ancestor directory of `#virtualFiles`. */
  #virtualDirs = new Map<string, FileSystemEntries>();
  /** Cached declaration roots from `parseConfigFile` for the current overlay config and `.d.ts` set. */
  #configuredCache?:
    | {
        key: string;
        declarations: readonly string[];
      }
    | undefined;

  /**
   * Starts a checker API for a project root without creating its first snapshot.
   *
   * @param host - Environment of the checker. The checker copies its project settings and uses
   * them for its lifetime. Create a new checker to change them.
   * @throws If the checker API cannot start.
   */
  constructor(host: CheckerHost) {
    this.#host = host;
    this.#project = { ...host.project };
    this.#shadowTsconfigPath = path.join(host.root, ".stillwind-tsconfig.json");
    this.#api = this.#startApi();
  }

  /**
   * Converts a filename to its overlay key.
   *
   * @param fileName - Absolute filename from the checker or from prepared sources.
   * @returns The key that the host assigns to the file.
   */
  normalize(fileName: string): string {
    return this.#host.normalize(fileName);
  }

  /**
   * Builds virtual checker files using the project's TypeScript settings.
   *
   * @param sources - Prepared sources and probes for this request.
   * @param assets - Declarations grouped by compiler module ID.
   * @param inputs - Overlays and ambient declarations used for config reads and checker files.
   * @param cache - Checker buffers to reuse and update, as {@link prepareProject} describes.
   * @returns Virtual files, checker mappings, and declaration identities for the supplied sources.
   * @throws If configuration parsing, checker mapping, or declaration preparation fails.
   */
  prepareProject(
    sources: readonly TypeFactSource[],
    assets: ReadonlyMap<string, readonly AssetRecord[]>,
    inputs: TypeFactsInputs,
    cache?: CheckerSourceCache,
  ): PreparedProject {
    return prepareProject(
      sources,
      assets,
      (fileName) => this.#host.normalize(fileName),
      this.#shadowTsconfigPath,
      this.#project,
      inputs,
      this.#configuredDeclarations(inputs),
      cache,
    );
  }

  /**
   * Queries types once per expression in the current snapshot.
   *
   * @param checker - Checker that owns the current snapshot.
   * @param nodes - Expression nodes from that snapshot, in the requested order.
   * @returns Types in the same order. Undefined records a missing type. Answers are cached until the snapshot changes.
   * @throws If the checker query fails.
   */
  types(checker: Checker, nodes: readonly Node[]): (Type | undefined)[] {
    const keys = nodes.map((node) => `${node.getSourceFile().fileName}:${node.pos}:${node.end}`);
    const missing = new Map<string, Node>();
    for (const [index, key] of keys.entries()) {
      if (!this.#queryTypes.has(key)) {
        missing.set(key, nodes[index]);
      }
    }
    if (missing.size) {
      const values = checker.getTypeAtLocation([...missing.values()]);
      [...missing.keys()].forEach((key, index) => this.#queryTypes.set(key, values[index]));
    }
    return keys.map((key) => this.#queryTypes.get(key));
  }

  /**
   * Finds expression nodes once per file in the current snapshot.
   *
   * @param file - Source file from the current checker snapshot.
   * @returns Cached expression nodes in AST traversal order. Do not mutate the array.
   */
  expressions(file: SourceFile): readonly Node[] {
    let nodes = this.#queryNodes.get(file.fileName);
    if (!nodes) {
      const expressions: Node[] = [];
      visit(file, (node) => {
        if (isExpression(node)) {
          expressions.push(node);
        }
      });
      nodes = expressions;
      this.#queryNodes.set(file.fileName, nodes);
    }
    return nodes;
  }

  /**
   * Reads the consumer's declaration roots using the captured configuration overlays. Ordinary
   * source files selected by the consumer remain outside the generated project's root files.
   *
   * @param inputs - File replacements used while parsing the selected configuration.
   * @returns Declaration filenames selected by TypeScript, or an empty list for isolated settings.
   * Restores the overlay used by the retained snapshot before returning or throwing.
   * @throws If TypeScript cannot parse the selected configuration or its inherited files.
   */
  #configuredDeclarations(inputs: TypeFactsInputs): readonly string[] {
    if (this.#project.kind === "isolated") {
      return [];
    }
    const overlay = new Map(
      [...(inputs.overlayFiles ?? []), ...(inputs.ambientDeclarations ?? [])].map(
        ([name, text]) => [this.#host.normalize(name), text],
      ),
    );
    const cacheKey = configuredDeclarationCacheKey(overlay);
    if (this.#configuredCache?.key === cacheKey) {
      return this.#configuredCache.declarations;
    }
    const previous = this.#virtualFiles;
    const previousDirs = this.#virtualDirs;
    this.#virtualFiles = overlay;
    this.#virtualDirs = virtualDirectoryIndex(this.#virtualFiles.keys());
    try {
      const declarations = this.#api
        .parseConfigFile(this.#project.configPath)
        .fileNames.filter((file) => /\.d\.[cm]?ts$/i.test(file));
      this.#configuredCache = {
        key: cacheKey,
        declarations,
      };
      return declarations;
    } finally {
      this.#virtualFiles = previous;
      this.#virtualDirs = previousDirs;
    }
  }

  /**
   * Starts a checker API whose filesystem callbacks consult the current virtual overlay.
   *
   * @returns A new API using the project root, with timing collection enabled. Increments starts
   * before construction. Read callbacks update the filesystem counters.
   * @throws If API construction fails.
   */
  #startApi(): API {
    this.stats.starts += 1;
    const normalize = (fileName: string) => this.#host.normalize(fileName);
    return this.#host.start({
      directoryExists: (directoryName) => {
        const dir = normalize(directoryName).replace(/\/$/, "");
        return this.#virtualDirs.has(dir) ? true : serverFS.useOS;
      },
      fileExists: (fileName) => {
        this.dependencies.add(fileName);
        return this.#virtualFiles.has(normalize(fileName)) ? true : serverFS.useOS;
      },
      getAccessibleEntries: this.#host.listsOverlay
        ? (directoryName) => this.#overlayEntries(normalize(directoryName).replace(/\/$/, ""))
        : serverFS.useOS,
      readFile: (fileName) => {
        const overlay = this.#virtualFiles.get(normalize(fileName));
        if (overlay === undefined) {
          this.dependencies.add(fileName);
          this.stats.diskReadRequests += 1;
          return serverFS.useOS;
        }
        this.stats.overlayReads += 1;
        return overlay;
      },
      // Overlay files may not exist on disk, so the operating system cannot resolve or
      // stat them.
      realpath: (fileName) =>
        this.#virtualFiles.has(normalize(fileName)) ? serverFS.identity : serverFS.useOS,
      stat: (fileName) =>
        this.#virtualFiles.has(normalize(fileName)) ? serverFS.fakeStat : serverFS.useOS,
      writeFile: serverFS.noop,
      removeFile: serverFS.noop,
    });
  }

  /**
   * Lists the overlay entries directly below a directory.
   *
   * @param directory - Normalized directory without a trailing slash.
   * @returns Overlay files and directories below `directory`, or a server read when the overlay
   * has no entries there.
   */
  #overlayEntries(directory: string): FileSystemEntries | typeof serverFS.useOS {
    return this.#virtualDirs.get(directory) ?? serverFS.useOS;
  }

  /**
   * Disposes the previous snapshot and API, then replaces the API without clearing counters.
   *
   * @throws If creation of the replacement API fails.
   */
  restart(): void {
    this.#disposeApi();
    this.dependencies.clear();
    this.#configuredCache = undefined;
    this.#api = this.#startApi();
  }

  /**
   * Releases the API and all answers whose objects belong to its snapshot.
   */
  #disposeApi(): void {
    const snapshot = this.#snapshot;
    this.#snapshot = undefined;
    this.#clearQueries();
    try {
      snapshot?.dispose();
    } catch {
      // A crashed checker process or poisoned WASM reactor rejects release RPCs; continue cleanup.
    }
    try {
      this.#api.close();
    } catch {
      // Ignore transport errors from an already-dead API so restart() can start a clean one.
    }
  }

  /**
   * Discards query results before replacing a checker snapshot.
   */
  #clearQueries(): void {
    this.properties.named.clear();
    this.properties.all.clear();
    this.#queryTypes.clear();
    this.#queryNodes.clear();
    this.diagnostics.clear();
  }

  /**
   * Replaces virtual files and retains the new snapshot after releasing the previous one.
   *
   * @param prepared - Complete normalized virtual project, retained as the new filesystem overlay.
   * @returns The checker project from the new snapshot. Snapshot counters are incremented after update.
   * @throws If snapshot update or disposal fails, or the generated project cannot be opened.
   */
  updateProject(prepared: PreparedProject) {
    const changed: string[] = [];
    const created: string[] = [];
    const deleted: string[] = [];
    for (const [fileName, contents] of prepared.virtualFiles) {
      if (!this.#virtualFiles.has(fileName)) {
        (this.#host.exists(fileName) ? changed : created).push(fileName);
      } else if (this.#virtualFiles.get(fileName) !== contents) {
        changed.push(fileName);
      }
    }
    for (const fileName of this.#virtualFiles.keys()) {
      if (!prepared.virtualFiles.has(fileName)) {
        (this.#host.exists(fileName) ? changed : deleted).push(fileName);
      }
    }
    this.#virtualFiles = prepared.virtualFiles;
    this.#virtualDirs = virtualDirectoryIndex(this.#virtualFiles.keys());

    if (this.#snapshot && changed.length === 0 && created.length === 0 && deleted.length === 0) {
      const project = this.#snapshot.getConfiguredProject(this.#shadowTsconfigPath);
      if (project) {
        return project;
      }
    }

    this.#clearQueries();
    const next = this.#snapshot
      ? this.#snapshot.update({
          fileNotifications: {
            changed,
            created,
            deleted,
          },
          // Without this option, the new snapshot keeps the shadow project's previous program.
          ensurePrograms: true,
        })
      : this.#api.createSnapshot({
          openProjects: [this.#shadowTsconfigPath],
        });
    this.stats.snapshots += 1;
    if (this.#snapshot) {
      this.stats.incrementalSnapshots += 1;
    }
    this.#snapshot?.dispose();
    this.#snapshot = next;
    const project = next.getConfiguredProject(this.#shadowTsconfigPath);
    if (!project) {
      throw new Error("tsrs could not open the Stillwind shadow project");
    }
    return project;
  }

  /**
   * Releases the checker API and all objects owned by its snapshot.
   */
  close(): void {
    this.#disposeApi();
    this.dependencies.clear();
    this.#virtualFiles = new Map();
    this.#virtualDirs = new Map();
    this.#configuredCache = undefined;
  }
}

/**
 * Indexes all normalized ancestor directories of the supplied virtual filenames with their direct
 * child files and subdirectories for O(1) `directoryExists` and `getAccessibleEntries` lookups.
 */
function virtualDirectoryIndex(fileNames: Iterable<string>): Map<string, FileSystemEntries> {
  const dirs = new Map<
    string,
    {
      files: Set<string>;
      directories: Set<string>;
    }
  >();
  const ensure = (dir: string) => {
    let entry = dirs.get(dir);
    if (!entry) {
      entry = {
        files: new Set(),
        directories: new Set(),
      };
      dirs.set(dir, entry);
    }
    return entry;
  };
  for (const name of fileNames) {
    let slash = name.lastIndexOf("/");
    if (slash < 0) {
      continue;
    }
    let dir = name.slice(0, slash);
    ensure(dir).files.add(name.slice(slash + 1));
    while (slash > 0) {
      const parentSlash = name.lastIndexOf("/", slash - 1);
      if (parentSlash < 0) {
        break;
      }
      const parentDir = name.slice(0, parentSlash);
      const hadParent = dirs.has(parentDir);
      ensure(parentDir).directories.add(dir.slice(parentSlash + 1));
      if (hadParent) {
        break;
      }
      dir = parentDir;
      slash = parentSlash;
    }
  }
  const index = new Map<string, FileSystemEntries>();
  for (const [dir, entry] of dirs) {
    index.set(dir, {
      files: [...entry.files],
      directories: [...entry.directories],
      symlinks: undefined,
    });
  }
  return index;
}

/**
 * Builds a deterministic cache key for `parseConfigFile` declaration discovery from JSON configs
 * and declaration file paths in the overlay.
 */
function configuredDeclarationCacheKey(overlay: ReadonlyMap<string, string>): string {
  const parts: string[] = [];
  for (const [name, text] of overlay) {
    if (name.endsWith(".json")) {
      parts.push(`J:${name}\0${text}`);
    } else if (/\.d\.[cm]?ts$/i.test(name)) {
      parts.push(`D:${name}`);
    }
  }
  parts.sort();
  return parts.join("\0\0");
}
