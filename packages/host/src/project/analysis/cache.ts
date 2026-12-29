import { mkdir, readdir, readFile, rename, rm, stat, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { fingerprint, type NativeTypeFact } from "@stillwind/native";
import type { PreparedSource, ProjectInput } from "@stillwind/projection";

import { cleanModuleId } from "../../compilation/index.ts";
import type { EditorResult } from "../../editor/index.ts";
import type { UnverifiedRange } from "../../semantics/index.ts";
import type { AnalysisResult } from "./project.ts";

/** Version of the stored format. A file with another version is ignored. */
const FORMAT = 3;

/**
 * Size and modification time of a file, or its absence. Two equal stamps mean that the file is
 * treated as unchanged.
 */
type FileStamp =
  | {
      /** Size in bytes. */
      size: number;
      /** Modification time in milliseconds since the epoch. */
      mtime: number;
    }
  | {
      /** The path did not exist. */
      missing: true;
    };

/** A stored analysis of one entry. */
export interface CachedAnalysis {
  /**
   * Fingerprints of the prepared sources that the result depends on, keyed by resolver identity:
   * the sources that the entry demands and every source that they import.
   */
  sources: Record<string, string>;
  /** Result with a reduced graph, as {@link reducedResult} creates it. */
  result: AnalysisResult;
  /** Answer to a `sort` query without protected ranges. */
  sort?: EditorResult | undefined;
}

/** Checker answers stored for one prepared source. */
export interface CachedSource {
  /** Fingerprint of the source text that the answers belong to. */
  text: string;
  /** Resolved identities of the source's imports, keyed by authored specifier. */
  imports?: Record<string, string>;
  /** Checker facts of the source and the import closure that they were collected with. */
  facts?: {
    /** Fingerprint of the texts of the source and of every source that it imports. */
    closure: string;
    /** Verified facts. */
    facts: NativeTypeFact[];
    /** Ranges of the source whose facts could not be verified. */
    unverified: UnverifiedRange[];
  };
}

/** Contents of a cache file. */
interface CacheFile {
  /** {@link FORMAT} of the writer. */
  format: number;
  /** Fingerprint of the configuration and of the entries' project. */
  key: string;
  /** Stamps of the files whose changes invalidate every entry. */
  files: Record<string, FileStamp>;
  /** Stored analyses keyed by entry resolver identity. */
  entries: Record<string, CachedAnalysis>;
  /** Stored checker answers keyed by source resolver identity. */
  sources: Record<string, CachedSource>;
  /** Stored component projections keyed by source resolver identity. */
  projections: Record<
    string,
    {
      /** Fingerprint of the serialized loaded input. */
      input: string;
      /** Prepared source with its projection. */
      source: PreparedSource;
    }
  >;
}

/**
 * Analysis results of one project stored in a file between runs. A result is reused while the
 * configuration key, the shared input files, and the sources that the result depends on are
 * unchanged. Reading or writing problems never fail analysis; they only make entries miss.
 *
 * The shared input files are the files that analysis reads besides the prepared sources: the CSS
 * graph, plugin files, files that the checker reads or probes, including paths that did not
 * exist, and the files of the Stillwind and TypeScript packages. A probed path that appears later
 * can change import resolution, so its absence is stored too.
 *
 * Writing drops the records of files that no longer exist. A run that reuses no stored record
 * replaces the whole file with the records and shared input files of that run, so records and
 * input files that earlier runs needed do not accumulate.
 */
export class AnalysisCache {
  /** Absolute path of the cache file. */
  readonly #file: string;
  /** Fingerprint that the stored file must have. */
  readonly #key: string;
  /** Validated shared input files of the stored file, kept when the file is written again. */
  readonly #files: Record<string, FileStamp>;
  /** Stored analyses, including the analyses that this run adds. */
  readonly #entries: Record<string, CachedAnalysis>;
  /** Stored checker answers, including the answers that this run adds. */
  readonly #sources: Record<string, CachedSource>;
  /** Stored component projections, including the projections that this run adds. */
  readonly #projections: CacheFile["projections"];
  /**
   * Fingerprints of the current texts that {@link lookup} read, keyed by resolver identity. Entries
   * share most of their sources, so each text is fingerprinted once.
   */
  readonly #texts = new Map<string, Promise<string | undefined>>();
  /** Whether this run reused a record that an earlier run stored. */
  #reused = false;
  /** Entries, sources, and projections that this run stored, keyed by resolver identity. */
  readonly #added = {
    entries: new Set<string>(),
    sources: new Set<string>(),
    projections: new Set<string>(),
  };

  private constructor(file: string, key: string, stored?: CacheFile) {
    this.#file = file;
    this.#key = key;
    this.#files = stored?.files ?? {};
    this.#entries = stored?.entries ?? {};
    this.#sources = stored?.sources ?? {};
    this.#projections = stored?.projections ?? {};
  }

  /**
   * Reads a cache file and keeps its analyses when its key matches and no shared input file
   * changed.
   *
   * @param file - Absolute path of the cache file. A missing or unreadable file gives an empty cache.
   * @param key - Fingerprint of the configuration and project that the analyses belong to.
   * @returns A cache that later writes to the same file.
   */
  static async open(file: string, key: string): Promise<AnalysisCache> {
    const fullKey = fingerprint(JSON.stringify([key, await toolStamps()]));
    try {
      const stored = JSON.parse(await readFile(file, "utf8")) as CacheFile;
      if (stored.format === FORMAT && stored.key === fullKey) {
        const current = await stamps(Object.keys(stored.files));
        if (Object.entries(stored.files).every(([id, stamp]) => sameStamp(stamp, current[id]))) {
          return new AnalysisCache(file, fullKey, stored);
        }
      }
    } catch {
      // A missing or damaged file is replaced on the next write.
    }
    return new AnalysisCache(file, fullKey);
  }

  /**
   * Finds a stored analysis whose sources still have the stored content.
   *
   * @param entry - Entry resolver identity.
   * @param read - Returns the current text of a source by resolver identity, or undefined when it
   * cannot be read. It is called once for each source in the lifetime of this cache.
   * @returns The stored analysis, or undefined when none is stored or a source changed.
   */
  async lookup(
    entry: string,
    read: (id: string) => Promise<string | undefined>,
  ): Promise<CachedAnalysis | undefined> {
    const stored = this.#entries[entry];
    if (!stored) {
      return undefined;
    }
    for (const [id, expected] of Object.entries(stored.sources)) {
      let text = this.#texts.get(id);
      if (!text) {
        text = read(id).then((value) => (value === undefined ? undefined : fingerprint(value)));
        this.#texts.set(id, text);
      }
      if ((await text) !== expected) {
        return undefined;
      }
    }
    this.#reused = true;
    return stored;
  }

  /**
   * Checks whether the file lists entries of files that no longer exist, so that a {@link save}
   * would remove them.
   *
   * @param entries - Entries of the current run, which exist.
   * @returns Whether a stored entry outside `entries` names a missing file.
   */
  async hasMissingEntries(entries: readonly string[]): Promise<boolean> {
    const current = new Set(entries);
    const others = Object.keys(this.#entries).filter((entry) => !current.has(entry));
    const exists = await Promise.all(
      others.map((entry) =>
        stat(cleanModuleId(entry)).then(
          () => true,
          () => false,
        ),
      ),
    );
    return exists.includes(false);
  }

  /**
   * Adds or replaces the analysis of an entry for the next {@link save}.
   *
   * @param entry - Entry resolver identity.
   * @param analysis - Analysis to store. The cache keeps the object.
   */
  store(entry: string, analysis: CachedAnalysis): void {
    this.#entries[entry] = analysis;
    this.#added.entries.add(entry);
  }

  /**
   * Finds the stored import answers of a source.
   *
   * @param id - Source resolver identity.
   * @param text - Fingerprint of the current source text.
   * @returns Resolved identities keyed by authored specifier, or undefined when none are stored for
   * this text.
   */
  imports(id: string, text: string): ReadonlyMap<string, string> | undefined {
    const stored = this.#sources[id];
    if (stored?.text !== text || !stored.imports) {
      return undefined;
    }
    this.#reused = true;
    return new Map(Object.entries(stored.imports));
  }

  /**
   * Finds the stored checker facts of a source.
   *
   * @param id - Source resolver identity.
   * @param closure - Fingerprint of the current texts of the source and of every source that it
   * imports.
   * @returns The stored facts, or undefined when none are stored for this closure.
   */
  facts(id: string, closure: string): NonNullable<CachedSource["facts"]> | undefined {
    const facts = this.#sources[id]?.facts;
    if (facts?.closure !== closure) {
      return undefined;
    }
    this.#reused = true;
    return facts;
  }

  /**
   * Adds or replaces the checker answers of a source for the next {@link save}.
   *
   * @param id - Source resolver identity.
   * @param source - Answers to store. The cache keeps the object.
   */
  storeSource(id: string, source: CachedSource): void {
    this.#sources[id] = source;
    this.#added.sources.add(id);
  }

  /**
   * Finds a stored projection of a component, or stores the projection that `prepare` creates.
   *
   * @param input - Loaded component that is not prepared yet.
   * @param prepare - Prepares `input` when no projection is stored for it.
   * @returns The stored or new prepared source.
   * @throws If `prepare` fails.
   */
  async prepared(
    input: ProjectInput,
    prepare: (input: ProjectInput) => Promise<PreparedSource>,
  ): Promise<PreparedSource> {
    const key = fingerprint(JSON.stringify(input));
    const stored = this.#projections[input.resolverId];
    if (stored?.input === key) {
      this.#reused = true;
      return stored.source;
    }
    const source = await prepare(input);
    if (source.kind === "projected") {
      this.#projections[input.resolverId] = {
        input: key,
        source,
      };
      this.#added.projections.add(input.resolverId);
    }
    return source;
  }

  /**
   * Writes the stored analyses with the stamps of the shared input files. Writing replaces the
   * file in one rename, so a concurrent reader sees the old or the new file.
   *
   * @param files - Paths of the shared input files that this run read. They are added to the files
   * that the opened file listed, or replace them when this run reused no stored record.
   * @returns Completion. Write failures are ignored.
   */
  async save(files: Iterable<string>): Promise<void> {
    const paths = new Set([...(this.#reused ? Object.keys(this.#files) : []), ...files]);
    const contents: CacheFile = {
      format: FORMAT,
      key: this.#key,
      files: await stamps(paths),
      entries: await this.#kept(this.#entries, this.#added.entries),
      sources: await this.#kept(this.#sources, this.#added.sources),
      projections: await this.#kept(this.#projections, this.#added.projections),
    };
    const temporary = `${this.#file}.${process.pid}.tmp`;
    try {
      await mkdir(path.dirname(this.#file), { recursive: true });
      await writeFile(temporary, JSON.stringify(contents));
      await rename(temporary, this.#file);
    } catch {
      await rm(temporary, { force: true }).catch(() => {});
    }
  }

  /**
   * Selects the records to write: the records of existing files, and only the records that this
   * run stored when it reused no stored record.
   *
   * @param records - Records keyed by resolver identity.
   * @param added - Resolver identities of the records that this run stored.
   * @returns The selected records.
   */
  async #kept<T>(
    records: Record<string, T>,
    added: ReadonlySet<string>,
  ): Promise<Record<string, T>> {
    const ids = Object.keys(records).filter((id) => this.#reused || added.has(id));
    const exists = await Promise.all(
      ids.map((id) =>
        stat(cleanModuleId(id)).then(
          () => true,
          () => false,
        ),
      ),
    );
    return Object.fromEntries(
      ids.flatMap((id, index) => (exists[index] ? [[id, records[id]]] : [])),
    );
  }
}

/**
 * Removes the parts of a result that a stored analysis does not need: compiled modules,
 * diagnostic batches, fixes, the sources that no unverified range names, and dependencies that
 * do not explain an incomplete analysis.
 *
 * @param result - Result of a complete transaction.
 * @returns A new result that shares the reports of `result`.
 */
export function reducedResult(result: AnalysisResult): AnalysisResult {
  const graph = result.graph;
  if (!graph) {
    return result;
  }
  const named = new Set(graph.unverified.map((range) => range.moduleId));
  return {
    ...result,
    graph: {
      ...graph,
      modules: [],
      batches: [],
      fixes: [],
      sources: graph.sources.filter((source) => named.has(source.moduleId)),
      dependencies: graph.dependencies.filter(
        (dependency) => dependency.status === "unresolved" || dependency.status === "unsupported",
      ),
    },
  };
}

/**
 * Reads the stamps of several paths.
 *
 * @param paths - Absolute paths.
 * @returns Stamps keyed by path. A path that cannot be read as a file is missing.
 */
async function stamps(paths: Iterable<string>): Promise<Record<string, FileStamp>> {
  const entries = await Promise.all(
    [...paths].map(async (file): Promise<[string, FileStamp]> => {
      try {
        const info = await stat(file);
        return [file, { size: info.size, mtime: info.mtimeMs }];
      } catch {
        return [file, { missing: true }];
      }
    }),
  );
  return Object.fromEntries(entries);
}

/**
 * Compares two stamps.
 *
 * @param a - Stored stamp.
 * @param b - Current stamp, or undefined when it was not read.
 * @returns Whether both describe the same file state.
 */
function sameStamp(a: FileStamp, b: FileStamp | undefined): boolean {
  if (!b || "missing" in a || "missing" in b) {
    return !!b && "missing" in a && "missing" in b;
  }
  return a.size === b.size && a.mtime === b.mtime;
}

/** Stamps of the installed Stillwind and TypeScript files, read once per process. */
let tools: Promise<Record<string, FileStamp>> | undefined;

/**
 * Stamps the files whose code produces analysis results: this module, the entry and native
 * binaries of `@stillwind/native`, the package files of `@stillwind/projection` and `tsrs`, and
 * the package metadata of the component converters that projection uses.
 * A rebuilt or updated package changes a stamp even without a version change.
 *
 * @returns Stamps keyed by path.
 */
function toolStamps(): Promise<Record<string, FileStamp>> {
  return (tools ??= (async () => {
    const require = createRequire(import.meta.url);
    const files = [fileURLToPath(import.meta.url)];
    for (const name of ["@stillwind/native", "@stillwind/projection", "tsrs"]) {
      try {
        const entry = require.resolve(name);
        if (name === "@stillwind/projection") {
          // Projections record the versions of these converters, which projection resolves.
          const local = createRequire(entry);
          for (const converter of [
            "svelte2tsx",
            "svelte",
            "@vue/content-mapper",
            "@astrojs/astro2tsx",
          ]) {
            try {
              files.push(local.resolve(`${converter}/package.json`));
            } catch {
              // A converter that is not installed projects no file.
            }
          }
        }
        files.push(entry);
        const directory = path.dirname(entry);
        for (const candidate of [directory, path.dirname(directory)]) {
          for (const file of await readdir(candidate).catch(() => [])) {
            if (file.endsWith(".node") || file === "package.json") {
              files.push(path.join(candidate, file));
            }
          }
        }
      } catch {
        // A package that cannot be resolved here is not part of the stamps.
      }
    }
    return stamps(files);
  })());
}
