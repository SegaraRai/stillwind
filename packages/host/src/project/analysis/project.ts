import { existsSync } from "node:fs";
import { readFile } from "node:fs/promises";
import path from "node:path";

import { fingerprint, type BindingReport, type NativeDesignSystemLoader } from "@stillwind/native";
import { prepareSource } from "@stillwind/projection";

import {
  analyzeModule,
  analyzeModules,
  cleanModuleId,
  type ModuleAnalysis,
} from "../../compilation/index.ts";
import { CompilationProject, sourceKey } from "../../compilation/project.ts";
import { isStylesheet } from "../../css/index.ts";
import { queryPluginPaths } from "../../css/plugins/paths.ts";
import { pluginLoader, prepareSourcePlugins } from "../../css/plugins/session.ts";
import {
  EditorSnapshot,
  queryDesignSystem,
  type DesignSystemRequest,
  type DesignSystemResult,
  type EditorRequest,
  type EditorResult,
} from "../../editor/index.ts";
import type { EditorSnapshotCache } from "../../editor/snapshot.ts";
import type { CachedSyntaxTree } from "../../editor/source/bindings.ts";
import {
  TypeScriptFactsService,
  type TypeFactsBackend,
  type TypeScriptFactsStats,
} from "../../semantics/index.ts";
import { mapAnalysisReports } from "../diagnostic-map.ts";
import { StylesheetEditor } from "../stylesheet-editor.ts";
import { AnalysisCache, reducedResult, type CachedAnalysis } from "./cache.ts";
import { AnalysisCss, type AnalysisHost } from "./host.ts";

/**
 *  Result of an unpublished analysis at one project revision.
 */
export interface AnalysisResult {
  /** Entry resolver identity supplied to analyze. */
  entry: string;
  /** Project change counter captured when analysis was queued. */
  revision: number;
  /**
   * Complete describes available analysis inputs, even if reports contain compiler errors.
   * Incomplete retains partial findings or an exception. Stale and cancelled omit reports and graph.
   */
  status: "complete" | "incomplete" | "stale" | "cancelled";
  /** Findings mapped to original document URIs and zero-based UTF-16 positions. */
  reports: BindingReport[];
  /** Observed semantic graph, including dependency status and unavailable facts. Omitted on discard or early failure. */
  graph?: ModuleAnalysis;
  /** Caught exception as text. Compiler reports alone do not populate this field. */
  error?: string;
}

/** Location and key of the file that keeps {@link AnalysisProject.analyzeAll} results between runs. */
export interface AnalysisCacheOptions {
  /** Absolute path of the cache file. Each project needs its own file. */
  file: string;
  /**
   * Fingerprint of every input that the project's files do not cover, such as the evaluated
   * configuration. A stored result is reused only with the same key.
   */
  key: string;
}

/**
 * Owns open buffers, checker queries, and serialized analysis for one host.
 */
export class AnalysisProject {
  /** Prepared sources shared by analyses of different entries. */
  readonly #compilation = new CompilationProject(true);

  /** CSS state and dependencies owned by this project. */
  readonly #css: AnalysisCss;

  /** Owned host. The project serializes its operations and closes it during cleanup. */
  readonly host: AnalysisHost;

  /** Optional factory used once when semantic analysis first needs a backend. */
  readonly #backend?: (() => TypeFactsBackend) | undefined;

  /** Unsaved original buffers keyed by absolute path and captured before each queued operation. */
  readonly #documents = new Map<
    string,
    {
      /** Complete original document text. */
      source: string;
      /** Last accepted safe integer version while the path is open. */
      version: number;
    }
  >();

  /** Editor snapshots retained by entry identity until their project revision changes. */
  readonly #editors = new Map<
    string,
    {
      /** Project change counter represented by this snapshot. */
      revision: number;
      /** Immutable view used for editor queries: a script graph or one linted stylesheet. */
      snapshot: EditorSnapshot | StylesheetEditor;
      /** True when CSS definitions were recovered and structural edits require strict analysis. */
      recovered?: boolean;
    }
  >();

  /** Parsed syntax trees retained across revisions so unchanged files are not reparsed. */
  readonly #syntaxTrees = new Map<string, CachedSyntaxTree>();

  /**
   * Results of the last {@link analyzeAll} call, keyed by entry. {@link analyze} returns them while
   * the project revision stays the same.
   */
  #kept?: {
    /** Project change counter of the analyzed buffers. */
    revision: number;
    /** Results keyed by entry resolver identity. */
    results: Map<string, AnalysisResult>;
    /** Stored answers to `sort` queries without protected ranges, keyed by entry. */
    sort: Map<string, EditorResult>;
  };

  /** Lazily selected custom or Node semantic backend owned by this project. */
  #semantics?: TypeFactsBackend;

  /** Change counter used to discard pending analyses and editor answers. */
  #revision = 0;

  /** Shared editor state for one project revision and its active design-system loader. */
  #editorCache?: EditorSnapshotCache & {
    revision: number;
    loader: NativeDesignSystemLoader;
  };

  /** Serializes transactions and absorbs failures before subsequent work. */
  #queue: Promise<unknown> = Promise.resolve();

  /** Node backend retained separately to expose checker statistics. */
  #facts?: TypeScriptFactsService;

  /** Requests backend invalidation before the next transaction. */
  #dirty = true;

  /** Requests replacement of the cached CSS loader. */
  #cssDirty = true;

  /** Requests semantic disk-cache invalidation after an external change. */
  #diskDirty = true;

  /** Prevents transactions from producing new results during cleanup. */
  #closed = false;

  /**
   * Takes ownership of a backend without loading CSS or starting a checker.
   *
   * @param host - Initialized backend whose TypeScript environment uses the same root. Release
   * this project with `close` when its analysis services are no longer needed.
   * @param backend - Optional lazy semantic backend factory. Omission selects the Node checker.
   */
  constructor(host: AnalysisHost, backend?: () => TypeFactsBackend) {
    this.host = host;
    this.#css = new AnalysisCss(host);
    this.#backend = backend;
  }

  /**
   * Reads counters from the owned Node checker without exposing its mutable statistics object.
   * @returns A copy of the counters, or undefined before checker creation or with a custom backend.
   */
  get checkerStats(): TypeScriptFactsStats | undefined {
    return this.#facts && { ...this.#facts.stats };
  }

  /**
   * Stores an unsaved buffer. Changed text advances the revision and makes pending results stale.
   *
   * @param id - File path resolved from the process working directory when relative.
   * @param source - Complete original document text.
   * @param version - Safe integer greater than the open buffer's version. An identical buffer and
   * version have no effect. Identical text with a newer version updates only the version.
   * A document can restart its version sequence after closeDocument.
   * @throws If the version is invalid or does not increase for a changed open buffer.
   */
  update(id: string, source: string, version: number): void {
    id = path.resolve(id);
    const previous = this.#documents.get(id);
    if (previous?.version === version && previous.source === source) {
      return;
    }
    if (!Number.isSafeInteger(version) || (previous && previous.version >= version)) {
      throw new Error("Analysis document versions must increase");
    }
    this.#documents.set(id, {
      source,
      version,
    });
    if (previous?.source === source) {
      return;
    }
    if (this.#compilation.source(id)?.document.code !== source) {
      if (this.#keepsAnswers(id) || !this.reads().has(sourceKey(id))) {
        this.#compilation.edit(id);
      } else {
        this.#compilation.invalidate(id);
      }
    }
    this.#revision++;
    this.#dirty = true;
    this.#cssDirty ||= this.#css.affects(id);
  }

  /**
   * Removes an unsaved buffer and advances the revision when one existed.
   *
   * @param id - File path, resolved in the same way as update. Later reads use the host's source
   * provider. Unknown paths have no effect.
   */
  closeDocument(id: string): void {
    id = path.resolve(id);
    if (this.#documents.delete(id)) {
      if (this.#keepsAnswers(id) && existsSync(id)) {
        this.#compilation.edit(id);
      } else {
        this.#compilation.invalidate(id);
      }
      this.#revision++;
      this.#dirty = true;
      this.#cssDirty ||= this.#css.affects(id);
    }
  }

  /**
   * Lists the files that analysis has observed, for comparison with paths in watch notifications.
   *
   * @returns Keys from `sourceKey` for prepared sources, files that only CSS order traversals
   * read, files that CSS or plugins read, and paths
   * that the checker read or tested, including missing paths. A custom semantic backend contributes
   * nothing.
   */
  reads(): Set<string> {
    return new Set([
      ...this.#compilation.sourceKeys(),
      ...this.#compilation.orderingReadKeys(),
      ...[...this.#css.dependencies, ...(this.#facts?.dependencies ?? [])].map(sourceKey),
    ]);
  }

  /**
   * Applies changes that a watch notification reported for files without an open buffer, and makes
   * pending results stale. When every file is a stylesheet or a prepared source and still exists,
   * the next analysis reads only these files again. Any other file calls {@link invalidate}, because
   * a file that appears or disappears can change import resolution.
   *
   * @param files - Absolute paths of changed files. An empty list has no effect.
   */
  refreshFiles(files: readonly string[]): void {
    if (files.length === 0) {
      return;
    }
    if (!files.every((file) => this.#keepsAnswers(file) && existsSync(file))) {
      this.invalidate();
      return;
    }
    for (const file of files) {
      this.#compilation.edit(file);
      this.#cssDirty ||= this.#css.affects(file);
    }
    this.#revision++;
    this.#dirty = true;
  }

  /**
   * Tests whether a text change of a file leaves the checker answers of sources that do not import
   * it valid. It does for a prepared source, whose importers are known, and for a stylesheet, which
   * the checker does not read, unless the host's sources can depend on other buffers.
   *
   * @param id - Absolute path of the changed file.
   */
  #keepsAnswers(id: string): boolean {
    return (
      this.#compilation.source(id) !== undefined ||
      (isStylesheet(id) && !this.host.sourcesReadBuffers)
    );
  }

  /** Makes pending results stale. The next transaction rebuilds CSS and backend caches. */
  invalidate(): void {
    this.#compilation.invalidate();
    this.#revision++;
    this.#dirty = true;
    this.#cssDirty = true;
    this.#diskDirty = true;
  }

  /**
   * Lists the stylesheets that this project lints, using the document contents captured when this
   * method is called.
   *
   * @param editor - When false (the default), loads the original CSS and rejects invalid input.
   * When true, retries a failed load with recovered definitions so incomplete CSS can still
   * determine membership for completion, hover, and colors.
   * @returns Identities of the CSS entry and the imported files that the CSS host marks for lint,
   * in load order. Package CSS is excluded unless the host marks it. Returns an empty list
   * if the captured buffers become outdated before loading starts.
   * @throws If the project is closed, installing buffers or invalidating caches fails, or the
   * selected CSS loading mode fails.
   */
  stylesheets(editor = false): Promise<string[]> {
    const revision = this.#revision;
    const documents = new Map([...this.#documents].map(([id, document]) => [id, document.source]));
    const task = this.#queue.then(async () => {
      if (this.#closed) {
        throw new Error("Analysis project is closed");
      }
      if (!(await this.#installDocuments(documents, revision))) {
        return [];
      }

      if (editor) {
        return [...(await this.#css.editor()).lintSources];
      }
      await this.#css.load(true);
      return [...this.#css.lintSources];
    });
    this.#queue = task.catch(() => {});
    return task;
  }

  /**
   * Queues analysis using the document contents and revision captured when this method is called.
   *
   * @param entry - Full resolver identity of a supported target, or of a stylesheet that
   * {@link stylesheets} lists. A stylesheet's reports are its stylesheet lint findings, and its
   * result has no graph. Membership filtering is performed by AnalysisWorkspace, not by this
   * project.
   * @param signal - Optional cancellation checked before and after queued work. Cancellation
   * discards results without interrupting a checker query that has already started.
   * @returns Reports for the entry and demanded semantic dependencies. Host failures appear as
   * incomplete results with error text. Unavailable semantic information appears in the graph's
   * unverified ranges. Stale and cancelled results omit reports and graphs.
   */
  analyze(entry: string, signal?: AbortSignal): Promise<AnalysisResult> {
    const revision = this.#revision;
    const documents = new Map([...this.#documents].map(([id, document]) => [id, document.source]));
    const task = this.#queue.then(async (): Promise<AnalysisResult> => {
      const before = this.#discardReason(revision, signal);
      if (before) {
        return discardedResult(entry, revision, before);
      }
      const result =
        this.#keptResult(entry, revision) ?? (await this.#analyzeEntry(entry, revision, documents));
      const after = this.#discardReason(revision, signal);
      return after ? discardedResult(entry, revision, after) : result;
    });

    this.#queue = task.catch(() => {});
    return task;
  }

  /**
   * Loads targets together and prepares plugin candidates using the current buffers.
   *
   * @param entries - Full resolver IDs. The workspace must apply project membership rules first.
   * @returns Completion of preparation. Closed or outdated requests stop without publishing results.
   * Loading and plugin failures are left for each target's analysis to report. A failed plugin
   * runtime is discarded before retrying.
   */
  prepare(entries: readonly string[]): Promise<void> {
    const revision = this.#revision;
    const documents = new Map([...this.#documents].map(([id, document]) => [id, document.source]));
    const task = this.#queue.then(() => this.#prepareEntries(entries, revision, documents));
    this.#queue = task.catch(() => {});
    return task;
  }

  /**
   * Prepares entries together and analyzes the script entries in one graph, so that a module that
   * several entries reach is traversed, checked, and compiled once. Later {@link analyze} calls
   * for these entries return the same results until the buffers change.
   *
   * With a cache, an entry whose stored inputs are unchanged takes its stored result, and a `sort`
   * query without protected ranges takes its stored answer. The other entries are analyzed and
   * stored. A stored result has a reduced graph: no modules, batches, or fixes, only the sources that
   * unverified ranges name, and only unresolved and unsupported dependencies.
   *
   * @param entries - Full resolver IDs. The workspace must apply project membership rules first.
   * @param options - Optional cache file that keeps results between runs.
   * @returns Results in entry order, equal to the results of {@link analyze} for each entry. Results
   * of different entries share graph objects, so do not mutate them. An entry that cannot join the
   * shared graph, such as a stylesheet or a script that fails to load or scan, is analyzed alone.
   */
  analyzeAll(
    entries: readonly string[],
    options: {
      /** File that keeps results between runs. Omission analyzes every entry. */
      cache?: AnalysisCacheOptions | undefined;
    } = {},
  ): Promise<AnalysisResult[]> {
    const revision = this.#revision;
    const documents = new Map([...this.#documents].map(([id, document]) => [id, document.source]));
    const task = this.#queue.then(async (): Promise<AnalysisResult[]> => {
      const cache =
        options.cache && !this.#closed
          ? await AnalysisCache.open(options.cache.file, options.cache.key)
          : undefined;
      const stored = new Map<string, CachedAnalysis>();
      if (cache) {
        const read = cachedReader(documents);
        for (const entry of entries) {
          const analysis = await cache.lookup(entry, read);
          if (analysis) {
            stored.set(entry, analysis);
          }
        }
      }
      // A cache stores the entries that this transaction analyzes, so it does not skip kept results.
      const missed = entries.filter(
        (entry) => !stored.has(entry) && (cache || !this.#keptResult(entry, revision)),
      );
      if (missed.length > 0) {
        if (cache) {
          this.#compilation.usePreparation((input) => cache.prepared(input, prepareSource));
        }
        try {
          await this.#prepareEntries(missed, revision, documents);
          await this.#analyzeGraph(missed, revision, documents, cache);
        } finally {
          this.#compilation.usePreparation();
        }
      }
      if (stored.size > 0) {
        if (this.#kept?.revision !== revision) {
          this.#kept = { revision, results: new Map(), sort: new Map() };
        }
        for (const [entry, analysis] of stored) {
          this.#kept.results.set(entry, {
            ...analysis.result,
            revision,
          });
          if (analysis.sort) {
            this.#kept.sort.set(entry, analysis.sort);
          }
        }
      }
      const results: AnalysisResult[] = [];
      for (const entry of entries) {
        const before = this.#discardReason(revision);
        results.push(
          before
            ? discardedResult(entry, revision, before)
            : (this.#keptResult(entry, revision) ??
                (await this.#analyzeSnapshot(entry, revision, documents))),
        );
      }
      if (cache && missed.length > 0 && !this.#discardReason(revision)) {
        await this.#store(cache, missed, results, entries, revision);
      } else if (cache && (await cache.hasMissingEntries(entries))) {
        await cache.save([]);
      }
      return results;
    });
    this.#queue = task.catch(() => {});
    return task;
  }

  /**
   * Loads entries together and prepares plugin candidates. Runs inside a queued transaction.
   *
   * @param entries - Full resolver IDs.
   * @param revision - Revision captured with `documents`.
   * @param documents - Original buffers captured when the transaction was queued.
   * @returns Completion. Loading and plugin failures are left for each target's analysis.
   */
  async #prepareEntries(
    entries: readonly string[],
    revision: number,
    documents: ReadonlyMap<string, string>,
  ): Promise<void> {
    if (this.#closed || this.#discardReason(revision)) {
      return;
    }
    try {
      if (!(await this.#installDocuments(documents, revision))) {
        return;
      }

      const loader = await this.#css.load(true);
      if (this.#discardReason(revision)) {
        return;
      }
      await this.#compilation.prepare(entries, this.host, this.#css.session!);
      await prepareSourcePlugins(this.#css.session!, loader, this.#compilation.candidates());
    } catch {
      this.#css.discardPlugins();
      // Scoped analysis reports loading and preparation failures for their original targets.
    }
  }

  /**
   * Stores the analyses of entries that the cache did not answer, and writes the cache. An entry
   * whose result has an error, or whose imported sources are not all known, is not stored.
   *
   * @param cache - Cache opened for this transaction.
   * @param missed - Entries analyzed in this transaction.
   * @param results - Results of `entries`, in the same order.
   * @param entries - Entries of the transaction.
   * @param revision - Revision of the transaction.
   */
  async #store(
    cache: AnalysisCache,
    missed: readonly string[],
    results: readonly AnalysisResult[],
    entries: readonly string[],
    revision: number,
  ): Promise<void> {
    const request: EditorRequest = {
      kind: "sort",
    };
    for (const entry of missed) {
      const result = results[entries.indexOf(entry)];
      if (
        result.error !== undefined ||
        result.status === "stale" ||
        result.status === "cancelled"
      ) {
        continue;
      }
      let sources: Record<string, string> = {};
      if (result.graph) {
        const closure = this.#compilation.importClosure(
          result.graph.sources.map((source) => source.resolverId),
        );
        if (!closure) {
          continue;
        }
        sources = Object.fromEntries(
          [...closure].map(([id, source]) => [id, fingerprint(source.document.code)]),
        );
      } else if (!isStylesheet(entry)) {
        continue;
      }
      const editor = this.#editors.get(entry);
      let sort: EditorResult | undefined;
      if (editor?.revision === revision) {
        await editor.snapshot.prepare(entry, request);
        sort = editor.snapshot.query(entry, request);
      }
      cache.store(entry, {
        sources,
        result: reducedResult(result),
        sort,
      });
    }
    const prepared = new Set(this.#compilation.sourceKeys());
    await cache.save([...this.reads()].filter((key) => !prepared.has(key)));
  }

  /**
   * Fingerprints the import closure of every prepared source whose closure is known, so that
   * checker facts collected with the same closure can be reused.
   *
   * @returns Fingerprints of the texts of each source and of every source that it imports, keyed
   * by resolver identity.
   */
  #closureFingerprints(): Map<string, string> {
    const texts = new Map<string, string>();
    const text = (id: string, code: string) => {
      let value = texts.get(id);
      if (value === undefined) {
        value = fingerprint(code);
        texts.set(id, value);
      }
      return value;
    };
    const closures = new Map<string, string>();
    for (const key of this.#compilation.sourceKeys()) {
      const source = this.#compilation.source(key);
      const closure = source && this.#compilation.importClosure([source.resolverId]);
      if (source && closure) {
        closures.set(
          source.resolverId,
          fingerprint(
            JSON.stringify(
              [...closure]
                .map(([id, item]) => [id, text(id, item.document.code)])
                .sort((a, b) => (a[0] < b[0] ? -1 : 1)),
            ),
          ),
        );
      }
    }
    return closures;
  }

  /**
   * Finds a result that {@link analyzeAll} kept.
   *
   * @param entry - Full resolver identity.
   * @param revision - Revision of the current transaction.
   * @returns The kept result for that revision, or undefined.
   */
  #keptResult(entry: string, revision: number): AnalysisResult | undefined {
    return this.#kept?.revision === revision ? this.#kept.results.get(entry) : undefined;
  }

  /**
   * Analyzes one entry and keeps its editor snapshot. A script entry first goes through the shared
   * graph, which resolves the imports of every prepared source together. {@link #analyzeSnapshot}
   * asks the checker again for each source that it reaches, which takes many times longer in a
   * large project. Runs inside a queued transaction.
   *
   * @param entry - Full resolver identity.
   * @param revision - Revision captured with `documents`.
   * @param documents - Original buffers captured when the transaction was queued.
   * @returns The result of the shared graph, or of a separate analysis for a stylesheet or a script
   * that cannot join the graph.
   */
  async #analyzeEntry(
    entry: string,
    revision: number,
    documents: ReadonlyMap<string, string>,
  ): Promise<AnalysisResult> {
    if (!isStylesheet(entry)) {
      await this.#prepareEntries([entry], revision, documents);
      await this.#analyzeGraph([entry], revision, documents);
    }
    return this.#keptResult(entry, revision) ?? this.#analyzeSnapshot(entry, revision, documents);
  }

  /**
   * Analyzes the script entries in one graph and keeps their results and a shared editor snapshot.
   * Runs inside a queued transaction after {@link #prepareEntries}.
   *
   * @param entries - Full resolver IDs. Stylesheets and unsupported entries are skipped.
   * @param revision - Revision captured with `documents`.
   * @param documents - Original buffers captured when the transaction was queued.
   * @param cache - Optional cache whose import answers and facts the analysis reuses, and which
   * receives the answers and facts of every prepared source.
   * @returns Completion. A failure keeps no results, so each entry is analyzed alone and reports
   * its own failure.
   */
  async #analyzeGraph(
    entries: readonly string[],
    revision: number,
    documents: ReadonlyMap<string, string>,
    cache?: AnalysisCache,
  ): Promise<void> {
    const scripts = entries.filter((entry) => !isStylesheet(entry) && this.host.supports?.(entry));
    if (this.#closed || scripts.length === 0) {
      return;
    }
    try {
      if (!(await this.#installDocuments(documents, revision))) {
        return;
      }
      await this.#css.load();
      const loader = this.#css.loader!;
      const session = this.#css.session!;
      const inputs = { overlayFiles: documents };
      if (this.host.typeFacts !== false && this.host.typeFactsResolution) {
        // Traversal resolves imports that the link step leaves unanswered and records its failures.
        await this.#compilation
          .link(
            () => this.#semanticBackend(),
            this.host,
            session,
            inputs,
            cache &&
              ((source) => cache.imports(source.resolverId, fingerprint(source.document.code))),
          )
          .catch(() => {});
      }
      const closures = cache ? this.#closureFingerprints() : new Map<string, string>();
      for (const [id, closure] of closures) {
        const facts = cache?.facts(id, closure);
        if (facts) {
          this.#compilation.retainAvailableFacts(
            {
              resolverId: id,
            },
            facts.facts,
            facts.unverified,
          );
        }
      }
      const graphs = await analyzeModules(
        session,
        () => this.#semanticBackend(),
        scripts,
        this.host,
        this.#compilation,
        inputs,
      );
      if (this.#discardReason(revision) || graphs.size === 0) {
        return;
      }
      const editor = new EditorSnapshot(
        unionGraph(graphs.values()),
        session,
        loader,
        this.host.config,
        (await this.#css.plugins?.catalog()) ?? [],
        this.#css.plugins,
        this.#editorCacheFor(revision, pluginLoader(session) ?? loader),
      );
      const sortReports = editor.reports();
      const results = new Map<string, AnalysisResult>();
      for (const [entry, graph] of graphs) {
        const reports = await mapAnalysisReports(
          graph.batches.flatMap((batch) => batch.reports),
          graph.sources,
          (id) => this.host.read(id),
        );
        const documentUris = new Set(graph.sources.map((source) => source.document.uri));
        reports.push(
          ...sortReports.filter((report) => documentUris.has(report.primary.location.uri)),
        );
        results.set(entry, {
          entry,
          revision,
          status: analysisComplete(graph) ? "complete" : "incomplete",
          reports,
          graph,
        });
      }
      for (const entry of results.keys()) {
        this.#editors.set(entry, {
          revision,
          snapshot: editor,
        });
      }
      for (const [id, closure] of closures) {
        const source = this.#compilation.source(id)!;
        const imports = this.#compilation.linkedImports(id);
        const facts = this.#compilation.availableFacts(source);
        cache!.storeSource(id, {
          text: fingerprint(source.document.code),
          ...(imports && {
            imports: Object.fromEntries(imports),
          }),
          ...(facts && {
            facts: {
              closure,
              facts: facts.facts,
              unverified: facts.unverified,
            },
          }),
        });
      }
      if (this.#kept?.revision !== revision) {
        this.#kept = {
          revision,
          results: new Map(),
          sort: new Map(),
        };
      }
      for (const [entry, result] of results) {
        this.#kept.results.set(entry, result);
      }
    } catch {
      // Each entry is analyzed alone and reports the failure.
    }
  }

  /**
   * Queries the captured analysis for an entry. Buffer changes or cancellation discard its answer.
   * CSS completion, hover, resolution, and colors can load recovered definitions for incomplete
   * input. CSS sorting and lint fixes require the original graph to load successfully.
   * Plugin path completion and links read captured CSS inside the project root without loading
   * its graph or executing plugins.
   *
   * @param entry - Full resolver identity. The workspace applies target membership filtering.
   * @param request - Operation with offsets in the original UTF-16 document.
   * @param signal - Optional cancellation checked before and after queued work.
   * @returns The current editor answer, or undefined after closure, cancellation, a revision change,
   * failed entry analysis, or a semantic CSS query outside the graph's stylesheets marked for lint.
   * @throws If preparing a CSS query fails or the editor query rejects a candidate or preview.
   */
  query(
    entry: string,
    request: EditorRequest,
    signal?: AbortSignal,
  ): Promise<EditorResult | undefined> {
    const revision = this.#revision;
    const documents = new Map([...this.#documents].map(([id, document]) => [id, document.source]));
    const task = this.#queue.then(async () => {
      if (this.#closed || this.#discardReason(revision, signal)) {
        return undefined;
      }
      const stored =
        request.kind === "sort" &&
        !request.protectedRanges?.length &&
        this.#kept?.revision === revision
          ? this.#kept.sort.get(entry)
          : undefined;
      if (stored) {
        return stored;
      }
      if (isStylesheet(entry) && ["completion", "resolve", "links"].includes(request.kind)) {
        if (!(await this.#installDocuments(documents, revision, signal))) {
          return undefined;
        }
        const text = await this.host.css.read(entry).catch(() => undefined);
        if (text === undefined) {
          return undefined;
        }
        const navigation = await queryPluginPaths(entry, text, request, {
          root: this.host.root,
          names: this.host.config.plugins?.map((plugin) => plugin.name) ?? [],
          host: this.host.css.plugins,
          documentUri: (id) => this.host.css.documentUri(id),
        });
        if (navigation) {
          return this.#discardReason(revision, signal) ? undefined : navigation;
        }
      }
      const structural = request.kind === "sort" || request.kind === "fixes";
      if (structural && this.#editors.get(entry)?.recovered) {
        this.#editors.delete(entry);
      }
      if (this.#editors.get(entry)?.revision !== revision) {
        if (
          isStylesheet(entry) &&
          ["completion", "hover", "resolve", "colors", "colorPresentation"].includes(request.kind)
        ) {
          if (!(await this.#installDocuments(documents, revision, signal))) {
            return undefined;
          }
          const editor = await this.#css.editorSnapshot(entry);
          if (!editor) {
            return undefined;
          }
          this.#editors.set(entry, {
            revision,
            ...editor,
          });
        } else {
          await this.#analyzeEntry(entry, revision, documents);
        }
      }
      const snapshot = this.#editors.get(entry)?.snapshot;
      await snapshot?.prepare(entry, request);
      const result = snapshot?.query(entry, request);
      return this.#discardReason(revision, signal) ? undefined : result;
    });
    this.#queue = task.catch(() => {});
    return task;
  }

  /**
   * Answers a question about the design system, using the current buffers.
   *
   * @param request - Theme, utility, or variant request.
   * @returns The answer, or undefined when the captured buffers become outdated.
   * @throws If the project is closed, CSS loading fails, or a plugin fails.
   */
  designSystem(request: DesignSystemRequest): Promise<DesignSystemResult | undefined> {
    const revision = this.#revision;
    const documents = new Map([...this.#documents].map(([id, document]) => [id, document.source]));
    const task = this.#queue.then(async () => {
      if (this.#closed) {
        throw new Error("Analysis project is closed");
      }
      if (!(await this.#installDocuments(documents, revision))) {
        return undefined;
      }
      return queryDesignSystem(
        {
          ...(await this.#css.designSystem()),
          annotations: this.host.config.preview,
        },
        request,
      );
    });
    this.#queue = task.catch(() => {});
    return task;
  }

  /**
   * Marks the project closed, discards pending results, and waits for queued work before cleanup.
   * Repeated calls return without requesting further cleanup.
   *
   * @throws If checker or backend cleanup fails.
   * @returns A promise that resolves after queued analysis and cleanup. Repeated calls made after
   * closure starts return immediately. They do not wait for the first call's cleanup.
   */
  async close(): Promise<void> {
    if (this.#closed) {
      return;
    }

    this.#closed = true;
    this.#editors.clear();
    this.#syntaxTrees.clear();
    this.#revision++;
    await this.#queue;

    const results = await Promise.allSettled([
      Promise.resolve().then(() => this.#semantics?.close()),
      Promise.resolve().then(() => this.host.close()),
    ]);
    const errors = results.flatMap((result) =>
      result.status === "rejected" ? [result.reason] : [],
    );
    if (errors.length) {
      throw new AggregateError(errors, "Failed to close Stillwind analysis services");
    }
  }

  /**
   * Determines whether a captured operation can still publish its result.
   *
   * @param revision - Change counter captured when the operation was queued.
   * @param signal - Optional request cancellation, which takes precedence over staleness.
   * @returns The discard status, or undefined while the capture remains current.
   */
  #discardReason(revision: number, signal?: AbortSignal): "cancelled" | "stale" | undefined {
    if (signal?.aborted) {
      return "cancelled";
    }
    if (revision !== this.#revision) {
      return "stale";
    }
    return undefined;
  }

  /**
   * Installs captured buffers, refreshes caches, and retains an editor snapshot after compilation.
   *
   * @param entry - Supported full resolver identity to analyze.
   * @param revision - Change counter associated with the captured documents.
   * @param documents - Independent map of open absolute paths to original text.
   * @returns Findings mapped to original documents. Host failures become incomplete results with error text.
   */
  async #analyzeSnapshot(
    entry: string,
    revision: number,
    documents: ReadonlyMap<string, string>,
  ): Promise<AnalysisResult> {
    const result: AnalysisResult = { entry, revision, status: "incomplete", reports: [] };
    try {
      if (this.#closed) {
        throw new Error("Analysis project is closed");
      }
      if (!(await this.#installDocuments(documents, revision))) {
        return result;
      }
      if (isStylesheet(entry)) {
        const stylesheet = await this.#css.stylesheet(entry);
        result.reports = stylesheet.reports;
        result.status = "complete";
        this.#editors.set(entry, {
          revision,
          snapshot: stylesheet.snapshot,
        });
        return result;
      }
      if (!this.host.supports?.(entry)) {
        throw new Error(`The ${this.host.constructor.name} host cannot analyze ${entry}`);
      }
      await this.#css.load();
      const loader = this.#css.loader!;
      const session = this.#css.session!;
      const graph = await analyzeModule(
        session,
        () => this.#semanticBackend(),
        entry,
        this.host,
        {
          overlayFiles: documents,
        },
        revision === this.#revision ? this.#compilation : undefined,
      );
      result.graph = structuredClone(graph);
      result.reports = await mapAnalysisReports(
        graph.batches.flatMap((batch) => batch.reports),
        graph.sources,
        (id) => this.host.read(id),
      );
      const editor = new EditorSnapshot(
        graph,
        session,
        loader,
        this.host.config,
        (await this.#css.plugins?.catalog()) ?? [],
        this.#css.plugins,
        this.#editorCacheFor(revision, pluginLoader(session) ?? loader),
      );
      result.reports.push(...editor.reports());
      this.#editors.set(entry, {
        revision,
        snapshot: editor,
      });
      result.status = analysisComplete(graph) ? "complete" : "incomplete";
    } catch (error) {
      result.error = error instanceof Error ? error.message : String(error);
      if (error instanceof Error && "reports" in error && Array.isArray(error.reports)) {
        result.reports = error.reports as BindingReport[];
      }
    }
    return result;
  }

  /**
   * Returns the editor state that snapshots of one revision and loader share, replacing the state
   * of another revision or loader.
   *
   * @param revision - Revision of the current transaction.
   * @param loader - Active design-system loader of the session.
   * @returns The shared cache.
   */
  #editorCacheFor(revision: number, loader: NativeDesignSystemLoader): EditorSnapshotCache {
    if (this.#editorCache?.revision !== revision || this.#editorCache.loader !== loader) {
      this.#editorCache = {
        revision,
        loader,
        scans: new Map(),
        points: new Map(),
        sortReports: new Map(),
        summary: (source) => this.#compilation.summary(source),
        projectGraph: () => this.#compilation.preparedGraph(),
        indexed: new Map(),
        syntaxTrees: this.#syntaxTrees,
      };
    }
    return this.#editorCache;
  }

  /**
   * Installs captured buffers and refreshes caches before work continues.
   *
   * @param documents - Original buffers captured with the supplied revision.
   * @param revision - Revision that owns this queued operation.
   * @param signal - Optional cancellation checked between host operations.
   * @returns Whether the operation can continue with these buffers after cache refresh.
   * @throws If installing buffers or refreshing host or checker caches fails.
   */
  async #installDocuments(
    documents: ReadonlyMap<string, string>,
    revision: number,
    signal?: AbortSignal,
  ): Promise<boolean> {
    await this.host.setDocuments(documents);
    if (this.#discardReason(revision, signal)) {
      return false;
    }
    await this.#resetCaches();
    return !this.#discardReason(revision, signal);
  }

  /**
   * Consumes dirty flags and invalidates semantic, CSS, and host caches as requested.
   *
   * @returns Completion of required invalidation, or no work when the project is clean.
   * @throws If semantic or host invalidation fails.
   */
  async #resetCaches(): Promise<void> {
    if (!this.#dirty) {
      return;
    }
    this.#dirty = false;
    if (this.#diskDirty) {
      this.#diskDirty = false;
      await this.#semantics?.invalidate();
    }
    if (this.#cssDirty) {
      this.#cssDirty = false;
      this.#css.invalidate();
    }
    await this.host.invalidate();
  }

  /**
   * Lazily selects the custom backend or creates the Node checker with fixed project settings.
   *
   * @returns The owned backend, or undefined when type facts are disabled.
   * @throws If backend creation fails.
   */
  #semanticBackend(): TypeFactsBackend | undefined {
    if (this.host.typeFacts === false) {
      return undefined;
    }
    if (!this.#semantics) {
      const backend = this.#backend?.();
      if (backend) {
        this.#semantics = backend;
      } else {
        this.#facts = new TypeScriptFactsService(this.host.typeFactsEnvironment);
        this.#semantics = this.#facts;
      }
    }
    return this.#semantics;
  }
}

/**
 * Creates a result that carries no reports or graph after a capture becomes unusable.
 *
 * @param entry - Requested resolver identity.
 * @param revision - Change counter captured when the request was queued.
 * @param status - Reason the capture was discarded.
 * @returns An empty analysis result preserving request identity and revision.
 */
function discardedResult(
  entry: string,
  revision: number,
  status: "stale" | "cancelled",
): AnalysisResult {
  return {
    entry,
    revision,
    status,
    reports: [],
  };
}

/**
 * Checks whether all demanded semantic inputs were available, independently of compiler error reports.
 *
 * An unresolved import alone does not leave the analysis incomplete. When a macro input needs a
 * type from that import, the checker cannot determine the type and the input's range is unverified.
 *
 * @param graph - Observed graph returned by compilation.
 * @returns Whether no ranges are unverified and every dependency source was loaded and scanned.
 */
function analysisComplete(graph: ModuleAnalysis): boolean {
  return (
    graph.unverified.length === 0 &&
    !graph.dependencies.some((dependency) => dependency.status === "unsupported")
  );
}

/**
 * Combines the graphs that {@link analyzeModules} returns for one shared graph.
 *
 * @param graphs - Results of one call, which share their source, module, and dependency objects.
 * @returns A graph with each source, dependency, module, and fix once.
 */
function unionGraph(graphs: Iterable<ModuleAnalysis>): ModuleAnalysis {
  const sources = new Set<ModuleAnalysis["sources"][number]>();
  const dependencies = new Set<ModuleAnalysis["dependencies"][number]>();
  const modules = new Map<string, ModuleAnalysis["modules"][number]>();
  const fixes = new Map<string, ModuleAnalysis["fixes"][number]>();
  for (const graph of graphs) {
    for (const source of graph.sources) {
      sources.add(source);
    }
    for (const dependency of graph.dependencies) {
      dependencies.add(dependency);
    }
    for (const module of graph.modules) {
      modules.set(module.moduleId, module);
    }
    for (const fix of graph.fixes) {
      fixes.set(JSON.stringify(fix), fix);
    }
  }
  return {
    entry: "",
    coverage: "observed",
    modules: [...modules.values()],
    batches: [],
    fixes: [...fixes.values()],
    sources: [...sources],
    dependencies: [...dependencies],
    unverified: [],
    generation: "complete",
  };
}

/**
 * Reads the current text of sources for cache lookups, once per file.
 *
 * @param documents - Open buffers keyed by absolute path, which take precedence over the disk.
 * @returns A reader that takes a resolver identity and returns the text of its file, or undefined
 * when the file cannot be read.
 */
function cachedReader(
  documents: ReadonlyMap<string, string>,
): (id: string) => Promise<string | undefined> {
  const texts = new Map<string, Promise<string | undefined>>();
  return (id) => {
    const file = path.resolve(cleanModuleId(id));
    let text = texts.get(file);
    if (!text) {
      const open = documents.get(file);
      text =
        open !== undefined ? Promise.resolve(open) : readFile(file, "utf8").catch(() => undefined);
      texts.set(file, text);
    }
    return text;
  };
}
