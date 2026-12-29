import type {
  BindingReport,
  NativeDiagnosticBatch,
  NativeModuleSummary,
  NativeProjectSession,
  NativeTypeFact,
} from "@stillwind/native";
import {
  checkerEnvironment,
  PreparationError,
  prepareSource,
  type CheckerEnvironment,
  type PreparedSource,
  type ProjectInput,
} from "@stillwind/projection";

import {
  TypeFactsError,
  type TypeFactsBackend,
  type TypeFactSource,
  type UnverifiedRange,
} from "../semantics/backend.ts";
import { loadSource, type CompilerHost } from "./host.ts";
import { byteToUtf16, cleanModuleId } from "./module-source.ts";
import { ResolutionMismatchError, type CompilationProject } from "./project.ts";
import type { ModuleAnalysis, ModuleCompileOptions, SemanticDependency } from "./request.ts";
import { startPhase, tracePhase } from "./trace.ts";

/**
 * Compilation failure carrying diagnostic batches for the same report format used by collect mode.
 * Its message renders those reports with source locations.
 */
export class CompilationFailure extends Error {
  /**
   * Report batches grouped by compiler module identity. The supplied array is retained without
   * copying.
   */
  readonly batches: readonly NativeDiagnosticBatch[];

  /**
   * Builds an error message from the supplied reports and preserves an optional cause.
   *
   * @param batches - Reports to retain, in message order.
   * @param cause - Optional preparation or checker failure that produced these reports.
   */
  constructor(batches: readonly NativeDiagnosticBatch[], cause?: unknown) {
    super(
      batches
        .flatMap((batch) => batch.reports)
        .map((report) => formatReport(report))
        .join("\n"),
      {
        cause,
      },
    );
    this.batches = batches;
  }
}

/**
 * Converts a `file://` URI to a readable filesystem path without requiring Node built-ins.
 *
 * @param uri - Source document URI or filesystem path.
 * @returns Decoded filesystem path for `file://` URIs, or the original string otherwise.
 */
export function displayUri(uri: string): string {
  if (!uri.startsWith("file://")) {
    return uri;
  }
  try {
    const pathname = decodeURIComponent(new URL(uri).pathname);
    return /^\/[A-Za-z]:\//.test(pathname) ? pathname.slice(1) : pathname;
  } catch {
    return uri;
  }
}

/**
 * Formats a compiler report for an Error message or terminal output.
 *
 * @param report - Structured report with a primary label, related labels, and notes.
 * @param options - `primaryLocation: false` omits the primary path and range, for hosts that
 * display the primary location separately, such as the Vite error overlay.
 * @returns Text with one-based line and column ranges for source labels, followed by related labels
 * and notes. Document-scoped primary labels use only the path.
 */
export function formatReport(
  report: BindingReport,
  options: {
    /** False omits the primary path and range. Omission includes them. */
    primaryLocation?: boolean;
  } = {},
): string {
  const { location, scope } = report.primary;
  const primaryPath = displayUri(location.uri);
  const at =
    scope === "document"
      ? primaryPath
      : `${primaryPath}:${location.startLine + 1}:${location.startColumn + 1}-${location.endLine + 1}:${location.endColumn + 1}`;
  const details = [
    ...(report.primary.message ? [`  note: ${report.primary.message}`] : []),
    ...report.related.map((label) => {
      const loc = label.location;
      const relatedPath = displayUri(loc.uri);
      const relatedAt =
        label.scope === "document"
          ? relatedPath
          : `${relatedPath}:${loc.startLine + 1}:${loc.startColumn + 1}`;
      return `  related: ${relatedAt}${label.message ? `: ${label.message}` : ""}`;
    }),
    ...report.notes.map((note) => `  note: ${note}`),
  ];
  const heading = `${report.code}: ${report.message}`;
  return [options.primaryLocation === false ? heading : `${at}: ${heading}`, ...details].join("\n");
}

/** Result of host resolution for one import. Null records an import the host does not resolve. */
type HostResolution = Awaited<ReturnType<CompilerHost["resolve"]>>;

/** Modules that one ordering import reaches. */
interface OrderingReach {
  /** Compiler identities of the modules with styles whose CSS comes first. */
  targets: Set<string>;
  /** Resolver identities of the modules that the traversal reads, which the importer watches. */
  reads: Set<string>;
}

/** One name of a module that ordering imports request. */
interface OrderingNode {
  /** Resolver identity of the module. */
  id: string;
  /** Compiler identity of the module when its own CSS comes first, or undefined. */
  target?: string;
  /** Requests that the traversal follows from this one, in traversal order. */
  next: OrderingNode[];
  /** Settles when {@link target} and {@link next} are known, and is then removed. */
  pending?: Promise<void> | undefined;
  /** Modules that the traversal from this request reaches, once a graph has collected them. */
  reach?: OrderingReach;
}

/** Resolver and compiler identity of an ordering request, or undefined without a local source. */
type ResolvedOrderingModule = Promise<{ id: string; moduleId: string } | undefined>;

/** Ordering requests that graphs of one project revision and resolver domain share. */
interface OrderingRequests {
  /** Resolved modules keyed by {@link observedKey}. */
  modules: Map<string, ResolvedOrderingModule>;
  /** Requests keyed by {@link demandKey}. */
  nodes: Map<string, OrderingNode>;
}

/** Reference from one demand to another that it adds. */
interface DemandReference {
  /** {@link demandKey} of the source and the requested name. */
  key: string;
  /** Resolver identity of the demanded source. */
  source: string;
  /** Null for the source's own probes, `*` for a namespace, or an export name. */
  requested: string | null;
}

/** A traversed demand. Do not mutate it after its traversal has finished. */
interface Demand {
  /** Resolver identity of the demanded source. */
  source: string;
  /** Keys of the dependency records that this demand followed, as {@link observedKey} defines them. */
  dependencies: string[];
  /** Specifiers that lead to a loaded source, with the resolver identity of that source. */
  imports: {
    /** Authored module request. */
    specifier: string;
    /** Resolver identity of the loaded source. */
    id: string;
  }[];
  /** Demands that this demand adds, in the order in which they are pushed. */
  next: DemandReference[];
}

/** Collects prepared sources and semantic facts for one entry's demanded dependency graph. */
export class ModuleGraph {
  /** Prepared sources keyed by compiler identity, including sources that later fail scanning. */
  readonly #attempted = new Map<string, PreparedSource>();
  /** Successful scanner summaries keyed by compiler identity. */
  readonly #summaries = new Map<string, NativeModuleSummary>();
  /**
   * Summaries of modules that only ordering imports reached, keyed by compiler identity, for a
   * graph without a project.
   */
  readonly #orderingSummaries = new Map<string, NativeModuleSummary>();
  /** Ordering requests of a graph that shares none with a project. */
  readonly #orderingRequests: OrderingRequests = { modules: new Map(), nodes: new Map() };
  /**
   * Files already passed to the host's `watch`. A module is reached through many imports, and a
   * bundler can perform work for each registration.
   */
  readonly #watched = new Set<string>();
  /** Sources retained for compilation, keyed by full host identity. */
  readonly #sources = new Map<string, PreparedSource>();
  /**
   * Checker environments of retained sources. A prepared source is not mutated, so its
   * environment stays valid for as long as the graph retains it.
   */
  readonly #environments = new WeakMap<PreparedSource, CheckerEnvironment>();
  /** Correspondence from compiler identities to full host resolver identities. */
  readonly #resolverIds = new Map<string, string>();
  /** Observed import resolutions keyed by importing resolver identity and authored specifier. */
  readonly #resolutions = new Map<string, Map<string, string>>();
  /**
   * Dependency records already in the analysis result, keyed by importer and specifier.
   * Traversal follows a request again for every export that a demand names, so without this map
   * a shared module repeats its imports in the result once for each demand.
   */
  readonly #observed = new Map<string, SemanticDependency>();
  /**
   * Demands already traversed, keyed by {@link demandKey}. Entries of one graph share them, so a
   * module that several entries reach is traversed once. Graphs without an analysis also share
   * finished demands through {@link #sharedDemands}.
   */
  readonly #demands = new Map<string, Demand>();
  /** Entries registered by {@link collectDependencies}, keyed by resolver identity. */
  readonly #entries = new Map<
    string,
    {
      /** Whether the entry's probes required semantic traversal. */
      traversed: boolean;
    }
  >();
  /** Whether the probes of any entry require semantic traversal and checker collection. */
  #needsTypeFacts = false;
  /** Only this project revision may store scan results or install shared checker inputs. */
  readonly #projectRevision?: number | undefined;

  /** Initialized native session owned by the caller. */
  readonly session: NativeProjectSession;
  /** Lazy backend for checker queries, or undefined when unavailable. */
  readonly factsService: () => TypeFactsBackend | undefined;
  /** Stable source descriptors, loading, and resolver operations for this graph. */
  readonly host: CompilerHost;
  /** Diagnostic policy and captured checker inputs for one compilation. */
  readonly options: ModuleCompileOptions;
  /** Optional result object populated with observed sources, dependencies, reports, and unavailable ranges. */
  readonly analysis?: ModuleAnalysis | undefined;
  /** Optional prepared inputs shared across scoped graphs of the same project. */
  readonly project?: CompilationProject | undefined;

  /**
   * Uses a caller-owned session, host, and lazy semantic backend for one entry.
   * Supplying `analysis` retains unavailable dependencies and partial facts in that result.
   * Omitting it keeps checker and dependency failures strict.
   *
   * @param session - Initialized native session. The caller retains ownership.
   * @param factsService - Lazy backend for checker queries, or undefined when unavailable.
   * @param host - Stable source descriptors, loading, and resolver operations for this graph.
   * @param options - Diagnostic policy and captured checker inputs for one compilation.
   * @param analysis - Optional result object to populate with observed sources, dependencies,
   * reports, and unavailable ranges.
   * @param project - Optional prepared inputs shared across scoped graphs of the same project.
   */
  constructor(
    session: NativeProjectSession,
    factsService: () => TypeFactsBackend | undefined,
    host: CompilerHost,
    options: ModuleCompileOptions,
    analysis?: ModuleAnalysis,
    project?: CompilationProject,
  ) {
    this.session = session;
    this.factsService = factsService;
    this.host = host;
    this.options = options;
    this.analysis = analysis;
    this.project = project;
    this.#projectRevision = project?.revision;
  }

  /**
   * Prepares source and retains it for report mapping, even if a later scan fails.
   *
   * @param input - Original or already prepared source. Preparation must preserve resolverId.
   * @returns Prepared source. onModule runs before preparation and does not imply success.
   * @throws If preparation fails or changes the resolver identity. PreparationError becomes CompilationFailure.
   */
  async prepare(input: ProjectInput | PreparedSource): Promise<PreparedSource> {
    this.host.onModule?.(input.moduleId, input.resolverId);
    try {
      const captured = this.project?.source(input.resolverId);
      const source =
        captured?.resolverId === input.resolverId && captured.document.code === input.document.code
          ? captured
          : "kind" in input
            ? input
            : await tracePhase("prepare", 1, () => prepareSource(input));
      if (source.resolverId !== input.resolverId) {
        throw new Error(`Host changed resolver identity for ${input.resolverId}`);
      }
      this.#attempted.set(source.moduleId, source);
      this.analysis?.sources.push(source);
      return source;
    } catch (error) {
      if (error instanceof PreparationError) {
        throw this.#preparationFailure(input, error);
      }
      throw error;
    }
  }

  /**
   * Scans a prepared source without registering it in dependency traversal.
   *
   * @param source - Source with validated original document and projection correspondences.
   * @returns Native summary of imports, declarations, and semantic probes.
   * @throws CompilationFailure when scanning returns source diagnostics.
   */
  scan(source: PreparedSource): NativeModuleSummary {
    const cached = this.project?.summary(source);
    if (cached) {
      startPhase("scan-reuse")();
      return cached;
    }
    const result = tracePhase("scan", 1, () => this.session.scanSource(source));
    if (result.kind === "failed") {
      throw new CompilationFailure([result.batch]);
    }
    this.project?.retain(source, result.summary, this.#projectRevision);
    return result.summary;
  }

  /**
   * Looks up a summary retained during dependency traversal.
   *
   * @param moduleId - Compiler identity of the source.
   * @returns Its cached summary, or undefined when traversal did not retain one.
   */
  summary(moduleId: string): NativeModuleSummary | undefined {
    return this.#summaries.get(moduleId);
  }

  /**
   * Finds the host identity registered for a compiler module.
   *
   * @param moduleId - Compiler identity registered by dependency collection.
   * @returns Full resolver identity, including any query suffix.
   * @throws If the compiler refers to an unregistered module.
   */
  resolverId(moduleId: string): string {
    const id = this.#resolverIds.get(moduleId);
    if (id === undefined) {
      throw new Error(`Stillwind returned an unknown module: ${moduleId}`);
    }
    return id;
  }

  /**
   * Registers the entry and loads dependencies demanded by its semantic probes.
   *
   * A loaded dependency is compiled with all of its style calls, so traversal also follows
   * the probes of every loaded module, not only the imports of the demanded export.
   * Several entries can share one graph. Each demand is then traversed once, and
   * {@link reach} returns the part of the graph that one entry demands.
   *
   * @param entry - Prepared entry source.
   * @param entrySummary - Successful scan of that entry, with the same module identity.
   * @returns A promise that resolves after traversal. Analysis mode retains unresolved and
   * unsupported dependencies rather than failing the whole graph.
   * @throws If strict traversal fails or source identities conflict.
   */
  async collectDependencies(
    entry: PreparedSource,
    entrySummary: NativeModuleSummary,
  ): Promise<void> {
    const traversed = entrySummary.typeProbes.length > 0;
    this.#needsTypeFacts ||= traversed;
    this.#register(entry);
    this.#entries.set(entry.resolverId, { traversed });
    if (!traversed) {
      // The entry's demand is not recorded, because another entry that reaches this source
      // still has to traverse its imports.
      this.#dependencySummary(entry, entry, entrySummary);
      return;
    }
    const pending = [demandReference(entry.resolverId, null)];
    while (pending.length > 0) {
      const { key, source: id, requested } = pending.pop()!;
      if (this.#demands.has(key)) {
        continue;
      }
      const finished = this.#sharedDemands()?.get(key);
      if (finished && this.#reuseDemand(finished, entry, entrySummary)) {
        this.#demands.set(key, finished);
        pending.push(...finished.next);
        continue;
      }
      const demand: Demand = {
        source: id,
        dependencies: [],
        imports: [],
        next: [],
      };
      this.#demands.set(key, demand);
      // A scan failure in analysis mode removes a source that an earlier demand registered.
      const source = this.#sources.get(id);
      const summary = source && this.#dependencySummary(source, entry, entrySummary);
      if (!summary) {
        continue;
      }
      const dependencies = semanticDependencies(summary, requested);
      if (!dependencies) {
        // Every name without its own dependencies follows the imports of the whole module, so
        // these names share the namespace demand.
        demand.next.push(demandReference(id, "*"));
        pending.push(...demand.next);
        this.#shareDemand(key, demand);
        continue;
      }
      // Host resolutions are independent of each other, so they run together. Checker
      // resolution runs once, only for the specifiers that the host leaves unresolved.
      const hostResolutions = await Promise.allSettled(
        dependencies.map((dependency) => this.#resolveWithHost(source, dependency.source)),
      );
      const unresolved = new Set(
        dependencies
          .filter((_, index) => {
            const resolution = hostResolutions[index];
            return resolution.status === "fulfilled" && !resolution.value;
          })
          .map((dependency) => dependency.source),
      );
      let semanticResolutions: Promise<ReadonlyMap<string, string> | undefined> | undefined;
      const semanticId = async (specifier: string) =>
        (await (semanticResolutions ??= this.#semanticResolutions(source, unresolved)))?.get(
          specifier,
        );
      for (const [index, dependency] of dependencies.entries()) {
        demand.dependencies.push(observedKey(source.resolverId, dependency.source));
        const next = await this.#followDependency(
          source,
          dependency.source,
          hostResolutions[index],
          semanticId,
        );
        if (next) {
          demand.imports.push({ specifier: dependency.source, id: next.resolverId });
          demand.next.push(
            demandReference(next.resolverId, dependency.imported),
            demandReference(next.resolverId, null),
          );
        }
      }
      pending.push(...demand.next);
      this.#shareDemand(key, demand);
    }
  }

  /**
   * Returns the finished demands that strict graphs of the project's current revision share.
   *
   * An analysis records unresolved imports and failures of its own traversal, so it shares none.
   *
   * @returns Demands keyed by {@link demandKey}, or undefined when this graph cannot share them.
   */
  #sharedDemands(): Map<string, Demand> | undefined {
    return this.analysis
      ? undefined
      : this.#sharedCache<Demand>(`demands:${this.host.resolverDomain ?? ""}`);
  }

  /**
   * Returns a map that graphs of this graph's project revision share.
   *
   * @param name - Name of the map, as {@link CompilationProject.traversalCache} takes it.
   * @returns The map, or undefined without a project or after the project has changed.
   */
  #sharedCache<T>(name: string): Map<string, T> | undefined {
    // A graph that started before a change holds old text, which must not reach later graphs.
    return this.project && this.project.revision === this.#projectRevision
      ? this.project.traversalCache<T>(name)
      : undefined;
  }

  /**
   * Shares a finished demand when the project holds every source that it leads to.
   *
   * @param key - {@link demandKey} of the demand.
   * @param demand - Demand whose dependencies have all been followed.
   */
  #shareDemand(key: string, demand: Demand): void {
    const shared = this.#sharedDemands();
    if (
      shared &&
      this.project!.source(demand.source) &&
      demand.imports.every(({ id }) => this.project!.source(id))
    ) {
      shared.set(key, demand);
    }
  }

  /**
   * Registers the sources and import links of a demand that another graph traversed.
   *
   * @param demand - Demand from {@link #sharedDemands}.
   * @param entry - Entry source of the current traversal.
   * @param entrySummary - Summary of `entry`.
   * @returns False without a change to this graph when the demanded source is not registered.
   * @throws If scanning fails or source identities conflict.
   */
  #reuseDemand(demand: Demand, entry: PreparedSource, entrySummary: NativeModuleSummary): boolean {
    const source = this.#sources.get(demand.source);
    if (!source) {
      return false;
    }
    this.#dependencySummary(source, entry, entrySummary);
    for (const { specifier, id } of demand.imports) {
      this.#link(source.resolverId, specifier, id);
      if (!this.#sources.has(id)) {
        const dependency = this.project!.source(id)!;
        this.host.onModule?.(dependency.moduleId, dependency.resolverId);
        this.#attempted.set(dependency.moduleId, dependency);
        this.#register(dependency);
      }
    }
    return true;
  }

  /**
   * Records the loaded source that an import leads to and watches its file.
   *
   * @param importer - Resolver identity of the importing source.
   * @param specifier - Authored module request.
   * @param id - Resolver identity of the imported source.
   */
  #link(importer: string, specifier: string, id: string): void {
    let resolutions = this.#resolutions.get(importer);
    if (!resolutions) {
      this.#resolutions.set(importer, (resolutions = new Map()));
    }
    resolutions.set(specifier, id);
    this.#watch(id);
  }

  /**
   * Passes a file to the host's `watch` unless this graph has already passed it.
   *
   * @param id - Full resolver identity of a source that the entry depends on.
   */
  #watch(id: string): void {
    if (!this.#watched.has(id)) {
      this.#watched.add(id);
      this.host.watch(id);
    }
  }

  /**
   * Finds the part of the graph that one entry demands, which is the graph that
   * {@link collectDependencies} builds when the entry is the only entry.
   *
   * @param entry - Resolver identity of an entry passed to {@link collectDependencies}.
   * @returns Resolver identities of the demanded sources, starting with the entry, and keys of the
   * dependency records that the demands followed, in the format of {@link observedKey}. Both lists
   * are in the order in which traversal of the entry alone registers them.
   */
  reach(entry: string): {
    /** Resolver identities of the sources that the entry's demands visit. */
    sources: string[];
    /** Keys of the dependency records that those demands followed. */
    dependencies: string[];
  } {
    const sources = new Set([entry]);
    const dependencies = new Set<string>();
    if (!this.#entries.get(entry)?.traversed) {
      return {
        sources: [...sources],
        dependencies: [],
      };
    }
    const visited = new Set<string>();
    // Pops demands in the order of collectDependencies, which registers each source when a
    // demand first follows an import to it.
    const pending = [demandKey(entry, null)];
    for (let key = pending.pop(); key !== undefined; key = pending.pop()) {
      const demand = this.#demands.get(key);
      if (visited.has(key) || !demand) {
        continue;
      }
      visited.add(key);
      for (const dependency of demand.dependencies) {
        dependencies.add(dependency);
      }
      for (const next of demand.next) {
        sources.add(next.source);
        pending.push(next.key);
      }
    }
    return {
      sources: [...sources],
      dependencies: [...dependencies],
    };
  }

  /**
   * Attaches semantic facts and CSS value imports to the retained graph sources.
   *
   * @param entry - Registered entry whose transport imports remain unchanged.
   * @returns Copies of retained sources with native type facts. Analysis mode records unavailable
   * queries, while strict compilation requires a backend when facts are needed.
   * @throws If strict checker collection or a checker source contract fails.
   */
  async collectTypedSources(entry: PreparedSource) {
    const styled = this.analysis ? undefined : this.#styleSources(entry);
    const facts = this.#needsTypeFacts
      ? await tracePhase("type-facts", styled?.size ?? this.#sources.size, () =>
          this.#collectFacts(styled),
        )
      : new Map<string, NativeTypeFact[]>();
    const sources = [...this.#sources.values()].filter(
      (source) => !styled || styled.has(source.resolverId),
    );
    return sources.map((source) => ({
      ...source,
      ...(source.resolverId !== entry.resolverId &&
        this.#summaries.get(source.moduleId)?.macroImports && {
          stylesheetImports: this.host.stylesheetImports?.(source.resolverId),
        }),
      moduleCssImport:
        source.resolverId === entry.resolverId ? source.moduleCssImport : "stillwind/module-css",
      typeFacts: facts.get(source.moduleId) ?? [],
    }));
  }

  /**
   * Selects the retained sources that can change the entry's output.
   *
   * A dependency matters when it imports a Stillwind macro module, declares assets, imports module
   * CSS, or reaches such a source through the imports that traversal followed. Other dependencies
   * cannot export assets, and composition checks have nothing to check in them.
   *
   * @param entry - Registered entry, which is always selected.
   * @returns Resolver identities of the selected sources.
   */
  #styleSources(entry: PreparedSource): Set<string> {
    const selected = new Set<string>([entry.resolverId]);
    for (const source of this.#sources.values()) {
      const summary = this.#summaries.get(source.moduleId);
      if (
        summary &&
        (summary.macroImports > 0 || summary.moduleCssImports > 0 || summary.assets.length > 0)
      ) {
        selected.add(source.resolverId);
      }
    }
    let changed = true;
    while (changed) {
      changed = false;
      for (const [importer, targets] of this.#resolutions) {
        if (!selected.has(importer) && [...targets.values()].some((id) => selected.has(id))) {
          selected.add(importer);
          changed = true;
        }
      }
    }
    return selected;
  }

  /**
   * Converts a known checker failure to a report in original source coordinates.
   *
   * @param error - Failure caught during compilation.
   * @returns CompilationFailure for TypeFactsError whose source was prepared, otherwise the input.
   */
  failure(error: unknown): unknown {
    if (!(error instanceof TypeFactsError)) {
      return error;
    }
    const source = this.#attempted.get(error.moduleId);
    if (!source) {
      return error;
    }
    const range =
      error.start !== undefined && error.end !== undefined
        ? {
            start: byteToUtf16(source.document.code, error.start),
            end: byteToUtf16(source.document.code, error.end),
          }
        : undefined;
    const batch = this.session.reportSourceFailure({
      moduleId: source.moduleId,
      document: source.document,
      issue: error.issue,
      range,
      converter: source.kind === "projected" ? source.projection.converter : undefined,
    });
    return new CompilationFailure([batch], error);
  }

  /**
   * Registers the source and enforces one-to-one host and compiler identities within the graph.
   *
   * @param source - Prepared source to retain for traversal and compilation.
   * @throws If a compiler identity is shared or a host identity changes its compiler identity.
   */
  #register(source: PreparedSource): void {
    const previous = this.#resolverIds.get(source.moduleId);
    if (previous !== undefined && previous !== source.resolverId) {
      throw new Error(
        `Module identity ${source.moduleId} is shared by ${previous} and ${source.resolverId}`,
      );
    }
    const existing = this.#sources.get(source.resolverId);
    if (existing !== undefined && existing.moduleId !== source.moduleId) {
      throw new Error(`Resolver identity ${source.resolverId} changed module identity`);
    }
    this.#resolverIds.set(source.moduleId, source.resolverId);
    this.#sources.set(source.resolverId, source);
  }

  /**
   * Converts a preparation error into an original-document diagnostic batch.
   *
   * @param input - Source whose document metadata identifies the failing preparation.
   * @param error - Preparation issue with optional original UTF-16 range and converter identity.
   * @returns A compilation failure retaining the preparation error as its cause.
   */
  #preparationFailure(
    input: ProjectInput | PreparedSource,
    error: PreparationError,
  ): CompilationFailure {
    return new CompilationFailure(
      [
        this.session.reportSourceFailure({
          moduleId: input.moduleId,
          document: input.document,
          issue: error.issue,
          converter: error.converter,
          range: error.range,
        }),
      ],
      error,
    );
  }

  /**
   * Reuses or scans a source summary and records dependency syntax failures in analysis mode.
   *
   * @param source - Registered dependency or entry source.
   * @param entry - Entry source whose initial scan is already available.
   * @param entrySummary - Summary with the entry's compiler identity.
   * @returns A retained summary, or undefined after an analysis-mode scan failure removes the source.
   * @throws If scanning fails in strict mode or a summary changes the source's compiler identity.
   */
  #dependencySummary(
    source: PreparedSource,
    entry: PreparedSource,
    entrySummary: NativeModuleSummary,
  ): NativeModuleSummary | undefined {
    let summary: NativeModuleSummary;
    try {
      summary =
        this.#summaries.get(source.moduleId) ??
        (source.resolverId === entry.resolverId ? entrySummary : this.scan(source));
    } catch (error) {
      if (!this.analysis || !(error instanceof CompilationFailure)) {
        throw error;
      }
      this.analysis.batches.push(...error.batches);
      this.#sources.delete(source.resolverId);
      for (const dependency of this.analysis.dependencies) {
        if (dependency.id === source.resolverId) {
          dependency.status = "unsupported";
        }
      }
      return undefined;
    }
    if (summary.moduleId !== source.moduleId) {
      throw new Error(`Scanner changed module identity for ${source.resolverId}`);
    }
    this.#summaries.set(source.moduleId, summary);
    return summary;
  }

  /**
   * Attaches checker environments, scanner probes, and observed resolutions to retained sources.
   *
   * @returns Checker inputs in source registration order. Missing summaries are scanned and cached.
   * @throws If scanning or checker preparation fails.
   */
  #checkerSources(): TypeFactSource[] {
    return [...this.#sources.values()].map((source) => {
      const summary = this.#summaries.get(source.moduleId) ?? this.scan(source);
      this.#summaries.set(source.moduleId, summary);
      let environment = this.#environments.get(source);
      try {
        if (!environment) {
          environment = checkerEnvironment(source);
          this.#environments.set(source, environment);
        }
      } catch (error) {
        if (error instanceof PreparationError) {
          throw this.#preparationFailure(source, error);
        }
        throw error;
      }
      return {
        ...source,
        ...environment,
        checkerSpans: summary.checkerSpans,
        checkerBindings: summary.checkerBindings,
        probes: summary.typeProbes,
        resolutions: summary.moduleSpecifiers.flatMap((specifier) => {
          const id = this.#resolutions.get(source.resolverId)?.get(specifier.source);
          return id
            ? [
                {
                  id,
                  start: specifier.start,
                  end: specifier.end,
                },
              ]
            : [];
        }),
      };
    });
  }

  /**
   * Collects declared assets for checker interpretation.
   *
   * @returns A new map from compiler identity to the corresponding scanner asset array.
   */
  #assets() {
    return new Map([...this.#summaries].map(([id, summary]) => [id, summary.assets]));
  }

  /**
   * Adds an unverified range for each retained probe when analysis mode has no usable facts.
   *
   * @param source - Source whose scanner probes use original UTF-8 byte coordinates.
   * @param reason - Explanation included in every added range. Strict mode has no analysis to update.
   */
  #unavailable(source: PreparedSource, reason: string): void {
    this.analysis?.unverified.push(
      ...(this.#summaries.get(source.moduleId)?.typeProbes ?? []).map((probe) => ({
        moduleId: source.moduleId,
        start: probe.start,
        end: probe.end,
        reason,
      })),
    );
  }

  /**
   * Requests checker resolutions when the host enables them, recording failures as unverified probes.
   *
   * @param source - Importing source whose resolver identity selects the returned map.
   * @param specifiers - Authored specifiers to resolve. Undefined resolves every import of `source`.
   * @returns Authored specifiers mapped to host identities, or undefined when disabled or unavailable.
   * @throws If resolution fails outside analysis mode.
   */
  async #semanticResolutions(
    source: PreparedSource,
    specifiers?: ReadonlySet<string>,
  ): Promise<ReadonlyMap<string, string> | undefined> {
    if (!this.host.typeFactsResolution) {
      return undefined;
    }
    try {
      const backend = this.factsService();
      if (!backend) {
        return undefined;
      }
      const end = startPhase("semantic-resolution");
      if (this.project && this.project.revision === this.#projectRevision) {
        const kept = this.project.resolvedImports(
          backend,
          source.resolverId,
          this.options.typeFactsInputs,
        );
        if (kept) {
          end(0);
          return kept;
        }
      }
      const sources = this.#checkerSources();
      // The checker reads imports of `source` only, so other sources need no answers.
      const own = sources.filter((item) => item.resolverId === source.resolverId);
      const selected = own.length > 0 ? own : sources;
      const resolutions =
        this.project && this.project.revision === this.#projectRevision
          ? await this.project.resolve(backend, selected, this.options.typeFactsInputs, specifiers)
          : await backend.resolveModules(
              selected,
              this.#assets(),
              this.options.typeFactsInputs,
              specifiers
                ? new Map(selected.map((item) => [item.resolverId, specifiers]))
                : undefined,
            );
      end(selected.length);
      return resolutions.get(source.resolverId);
    } catch (error) {
      if (!this.analysis) {
        throw error;
      }
      this.#unavailable(source, String(error));
    }
    return undefined;
  }

  /**
   * Resolves a demanded dependency, records its status, and loads supported source for traversal.
   *
   * @param source - Registered importing source.
   * @param specifier - Authored module request.
   * @param hostResolution - Settled result of {@link #resolveWithHost} for `specifier`.
   * @param semanticId - Checker fallback used when the host returns no resolution.
   * @returns Registered dependency source, or undefined for external, unresolved, or types-only
   * requests, and for sources that analysis mode cannot load.
   * @throws If strict loading fails. Analysis mode records loading failures and available diagnostics.
   */
  async #followDependency(
    source: PreparedSource,
    specifier: string,
    hostResolution: PromiseSettledResult<HostResolution>,
    semanticId: (specifier: string) => Promise<string | undefined>,
  ): Promise<PreparedSource | undefined> {
    const resolved = await this.#resolveDependency(specifier, hostResolution, semanticId);
    const key = observedKey(source.resolverId, specifier);
    let observed = this.#observed.get(key);
    if (!observed) {
      observed = {
        importer: source.resolverId,
        specifier,
        status: "unresolved",
      };
      this.#observed.set(key, observed);
      this.analysis?.dependencies.push(observed);
    }
    observed.id = resolved?.id;
    observed.status = !resolved ? "unresolved" : resolved.external ? "external" : "resolved";
    if (!resolved || resolved.external) {
      return undefined;
    }
    const id = this.project?.source(resolved.id)?.resolverId ?? resolved.id;
    observed.id = id;
    if (!this.#canLoadDependency(id, observed)) {
      return undefined;
    }
    this.#link(source.resolverId, specifier, id);
    try {
      let dependency = this.#sources.get(id);
      if (!dependency) {
        dependency = await this.prepare(await tracePhase("load", 1, () => this.#load(id)));
        this.#register(dependency);
      }
      return dependency;
    } catch (error) {
      if (!this.analysis) {
        throw error;
      }
      observed.status = "unsupported";
      this.analysis.unverified.push({
        moduleId: source.moduleId,
        reason: String(error),
      });
      if (error instanceof CompilationFailure) {
        this.analysis.batches.push(...error.batches);
      }
    }
    return undefined;
  }

  /**
   * Returns the ordering requests that this graph may reuse. Graphs of one project revision share
   * them, separately for each resolver domain.
   */
  #requests(): OrderingRequests {
    const domain = this.host.resolverDomain ?? "";
    const modules = this.#sharedCache<ResolvedOrderingModule>(`ordering-modules:${domain}`);
    const nodes = this.#sharedCache<OrderingNode>(`ordering-nodes:${domain}`);
    return modules && nodes ? { modules, nodes } : this.#orderingRequests;
  }

  /**
   * Returns the summaries of modules that only ordering imports reached. A project shares them
   * with the other graphs of its current revision.
   *
   * @returns Summaries keyed by compiler identity.
   */
  #orderingScans(): Map<string, NativeModuleSummary> {
    return this.#sharedCache<NativeModuleSummary>("ordering-summaries") ?? this.#orderingSummaries;
  }

  /**
   * Resolves the ordering imports of a source to the modules whose CSS comes first.
   *
   * Each import resolves to the module that declares the imported value, after named and
   * `export *` re-exports. When that module does not import a Stillwind macro module, its own
   * value imports are followed instead, so a module that reaches a component through a module
   * without styles still comes after the component. Imports that do not resolve, or resolve to
   * an external or types-only module, produce no entry. Every module that the traversal reads
   * is passed to the host's `watch`, so a change to it compiles the importer again.
   *
   * @param source - Importer whose ordering imports are resolved.
   * @param summary - Scan result of that importer.
   * @returns Ordering modules for the prepared source. Each entry keeps the authored import that
   * leads to it, in the order of the summary's imports.
   */
  async orderingModules(
    source: PreparedSource,
    summary: NativeModuleSummary,
  ): Promise<
    {
      source: string;
      imported: string;
      moduleId: string;
    }[]
  > {
    const modules: {
      source: string;
      imported: string;
      moduleId: string;
    }[] = [];
    for (const ordering of summary.orderingImports) {
      const reached = await this.#orderingTargets(
        source.resolverId,
        ordering.source,
        ordering.imported,
      );
      for (const id of reached.reads) {
        this.#watch(id);
      }
      for (const moduleId of reached.targets) {
        if (moduleId !== source.moduleId) {
          modules.push({
            source: ordering.source,
            imported: ordering.imported,
            moduleId,
          });
        }
      }
    }
    return modules;
  }

  /**
   * Returns the modules with styles that one import reaches, and the modules that the traversal
   * reads to find them.
   *
   * @param importer - Full resolver identity of the importing module.
   * @param specifier - Authored module request.
   * @param imported - Imported name, or `*` for a namespace import.
   * @returns Compiler identities of the modules with styles and resolver identities of the modules
   * read, both in traversal order. Do not mutate the sets.
   */
  async #orderingTargets(
    importer: string,
    specifier: string,
    imported: string,
  ): Promise<OrderingReach> {
    const root = await this.#orderingNode(this.#requests(), importer, specifier, imported);
    if (root?.reach) {
      return root.reach;
    }
    const reach: OrderingReach = {
      targets: new Set(),
      // The ordering of the importer depends on the text of every module that the traversal
      // reads, also when its summary is already retained.
      reads: new Set(),
    };
    if (!root) {
      return reach;
    }
    // Following each request once also stops re-export and import cycles.
    const visited = new Set<OrderingNode>();
    const pending = [root];
    while (pending.length > 0) {
      const node = pending.pop()!;
      if (visited.has(node)) {
        continue;
      }
      visited.add(node);
      if (node.pending) {
        await node.pending;
      }
      reach.reads.add(node.id);
      if (node.target !== undefined) {
        reach.targets.add(node.target);
      }
      for (let index = node.next.length - 1; index >= 0; index--) {
        pending.push(node.next[index]);
      }
    }
    root.reach = reach;
    return reach;
  }

  /**
   * Returns the shared node of one ordering request, and starts to find the requests that follow
   * from it when the node is new.
   *
   * @param requests - Requests of this graph's revision.
   * @param importer - Full resolver identity of the importing module.
   * @param specifier - Authored module request.
   * @param imported - Imported name, or `*` for a namespace import.
   * @returns The node, or undefined when the request does not resolve to a local source. The node
   * can still have {@link OrderingNode.pending}, because waiting for it here would deadlock on
   * import cycles.
   */
  async #orderingNode(
    requests: OrderingRequests,
    importer: string,
    specifier: string,
    imported: string,
  ): Promise<OrderingNode | undefined> {
    const request = observedKey(importer, specifier);
    let module = requests.modules.get(request);
    if (!module) {
      module = this.#resolveOrdering(importer, specifier);
      requests.modules.set(request, module);
    }
    const resolved = await module;
    if (!resolved) {
      return undefined;
    }
    const key = demandKey(resolved.id, imported);
    let node = requests.nodes.get(key);
    if (!node) {
      const created: OrderingNode = { id: resolved.id, next: [] };
      node = created;
      requests.nodes.set(key, created);
      created.pending = (async () => {
        const summary = await this.#orderingSummary(resolved.id, resolved.moduleId);
        const { declares, follow } = summary
          ? orderingRequests(summary, imported)
          : { declares: true, follow: [] };
        if (declares) {
          created.target = resolved.moduleId;
        }
        const next = await Promise.all(
          follow.map((entry) =>
            this.#orderingNode(requests, resolved.id, entry.source, entry.imported),
          ),
        );
        created.next = next.filter((value) => value !== undefined);
        created.pending = undefined;
      })();
    }
    return node;
  }

  /**
   * Returns the summary of a module that an ordering import reaches, scanning it when no
   * summary is retained.
   *
   * @param id - Full resolver identity of the module.
   * @param moduleId - Compiler identity of the module.
   * @returns The summary, or undefined when the module cannot be loaded or scanned.
   */
  async #orderingSummary(id: string, moduleId: string): Promise<NativeModuleSummary | undefined> {
    const scans = this.#orderingScans();
    const retained = this.#summaries.get(moduleId) ?? scans.get(moduleId);
    if (retained) {
      return retained;
    }
    const target = this.project?.source(id);
    const projected = target && this.project?.summary(target);
    if (projected) {
      return projected;
    }
    try {
      const input = await this.#load(id);
      this.project?.recordOrderingRead(id);
      const prepared = "kind" in input ? input : await prepareSource(input);
      // The project does not retain the module. A retained source becomes a checker input, so the
      // next semantic resolution of every later graph would install and resolve all sources again.
      const result = tracePhase("scan", 1, () => this.session.scanSource(prepared));
      if (result.kind === "failed") {
        return undefined;
      }
      scans.set(moduleId, result.summary);
      return result.summary;
    } catch {
      // Ordering is advisory: a module that cannot be scanned keeps the default order.
      return undefined;
    }
  }

  /**
   * Resolves one ordering specifier without loading the target.
   *
   * @param importer - Full resolver identity of the importing module.
   * @param specifier - Authored module request.
   * @returns The resolver identity and compiler identity of the target, or undefined when the
   * request does not resolve to a local source.
   */
  async #resolveOrdering(importer: string, specifier: string) {
    try {
      const resolved = await (this.host.resolveOrdering
        ? this.host.resolveOrdering(specifier, importer)
        : this.project
          ? this.project.resolveImport(this.host, specifier, importer)
          : this.host.resolve(specifier, importer, { skipSelf: true }));
      if (!resolved || resolved.external) {
        return undefined;
      }
      const id = this.project?.source(resolved.id)?.resolverId ?? resolved.id;
      if (sourceSupport(this.host, id) !== "source") {
        return undefined;
      }
      return {
        id,
        moduleId: this.project?.source(id)?.moduleId ?? this.host.describe(id).moduleId,
      };
    } catch {
      // Ordering is advisory: a module that cannot be resolved keeps the default order.
      return undefined;
    }
  }

  /**
   * Resolves an import with the host, through the project's cache when one is attached.
   *
   * @param source - Importer whose full resolver identity is passed to the host.
   * @param specifier - Authored module request.
   * @returns The host resolution, or null when the host has none.
   * @throws If host resolution fails.
   */
  #resolveWithHost(source: PreparedSource, specifier: string): Promise<HostResolution> {
    return tracePhase("resolve", 1, () =>
      this.project
        ? this.project.resolveImport(this.host, specifier, source.resolverId)
        : this.host.resolve(specifier, source.resolverId, { skipSelf: true }),
    );
  }

  /**
   * Uses host resolution first and a checker identity only when the host returns null.
   *
   * @param specifier - Authored module request.
   * @param hostResolution - Settled result of {@link #resolveWithHost} for `specifier`.
   * @param semanticId - Checker fallback used when the host returns no resolution.
   * @returns A resolution, or null when unavailable. Analysis mode converts host exceptions to null.
   * @throws If host resolution failed in strict mode.
   */
  async #resolveDependency(
    specifier: string,
    hostResolution: PromiseSettledResult<HostResolution>,
    semanticId: (specifier: string) => Promise<string | undefined>,
  ): Promise<HostResolution> {
    if (hostResolution.status === "rejected") {
      if (!this.analysis || hostResolution.reason instanceof ResolutionMismatchError) {
        throw hostResolution.reason;
      }
      return null;
    }
    if (hostResolution.value) {
      return hostResolution.value;
    }
    try {
      const fallback = await semanticId(specifier);
      return fallback ? { id: fallback } : null;
    } catch (error) {
      if (!this.analysis || error instanceof ResolutionMismatchError) {
        throw error;
      }
      return null;
    }
  }

  /**
   * Distinguishes traversable sources from dependencies whose types the checker supplies.
   *
   * @param id - Full resolved host identity.
   * @param observed - Mutable dependency record whose status becomes types when skipped.
   * @returns Whether the dependency should be loaded as source.
   */
  #canLoadDependency(id: string, observed: SemanticDependency): boolean {
    const support = sourceSupport(this.host, id);
    if (support !== "source") {
      observed.status = support;
      return false;
    }
    return true;
  }

  /**
   * Reuses a prepared project source or loads new input through the host.
   *
   * @param id - Full resolved dependency identity.
   * @returns A shared prepared source or new input from the host. Do not mutate cached sources.
   * @throws If host loading, description, or reading fails.
   */
  async #load(id: string): Promise<ProjectInput | PreparedSource> {
    const cached = this.project?.source(id);
    if (cached) {
      return cached;
    }
    return loadSource(this.host, id);
  }

  /**
   * Reuses facts that the project keeps and collects facts only for the other sources.
   *
   * @param backend - Backend whose installed project contains the sources.
   * @param project - Project that installed the sources for the current revision.
   * @param sources - Checker sources that {@link CompilationProject.install} returned.
   * @param selected - Resolver identities of the sources that need facts. Omission selects all.
   * @returns Facts keyed by compiler identity for every selected source.
   * @throws If strict checker collection fails.
   */
  async #collectWithRetainedFacts(
    backend: TypeFactsBackend,
    project: CompilationProject,
    sources: readonly TypeFactSource[],
    selected?: ReadonlySet<string>,
  ): Promise<Map<string, NativeTypeFact[]>> {
    const facts = new Map<string, NativeTypeFact[]>();
    const missing = sources.filter((source) => {
      if (selected && !selected.has(source.resolverId)) {
        return false;
      }
      const retained = project.facts(source);
      if (retained) {
        facts.set(source.moduleId, [...retained]);
      }
      return !retained;
    });
    if (missing.length === 0) {
      return facts;
    }
    const collected = await backend.collect(missing, this.#assets(), this.options.typeFactsInputs);
    for (const source of missing) {
      const value = collected.get(source.moduleId) ?? [];
      project.retainFacts(source, value);
      facts.set(source.moduleId, value);
    }
    return facts;
  }

  /**
   * Reuses available facts and unverified ranges that the project keeps and queries only missing sources.
   *
   * @param backend - Backend whose installed project contains the sources.
   * @param project - Project that installed the sources for the current revision.
   * @param sources - Checker sources that {@link CompilationProject.install} returned.
   * @param unverified - Mutable list that receives the unverified ranges of `sources`.
   * @returns Verified facts keyed by compiler identity.
   */
  async #collectAvailableWithRetainedFacts(
    backend: TypeFactsBackend,
    project: CompilationProject,
    sources: readonly TypeFactSource[],
    unverified: UnverifiedRange[],
  ): Promise<Map<string, NativeTypeFact[]>> {
    const facts = new Map<string, NativeTypeFact[]>();
    const missing = sources.filter((source) => {
      const retained = project.availableFacts(source);
      if (retained) {
        facts.set(source.moduleId, [...retained.facts]);
        unverified.push(...retained.unverified);
      }
      return !retained;
    });
    if (missing.length === 0) {
      return facts;
    }
    const available = await backend.collectAvailable(
      missing,
      this.#assets(),
      this.options.typeFactsInputs,
    );
    const unverifiedByModule = Map.groupBy(available.unverified, (range) => range.moduleId);
    for (const source of missing) {
      const sourceFacts = available.facts.get(source.moduleId) ?? [];
      const sourceUnverified = unverifiedByModule.get(source.moduleId) ?? [];
      project.retainAvailableFacts(source, sourceFacts, sourceUnverified);
      facts.set(source.moduleId, sourceFacts);
      unverified.push(...sourceUnverified);
    }
    return facts;
  }

  /**
   * Collects available facts for retained sources when entry probes require semantic information.
   *
   * @param selected - Resolver identities of the sources that need facts. Omission selects all.
   * Sources outside it still supply checker files when no project is installed.
   * @returns Facts keyed by compiler identity. Analysis mode records unavailable queries and may return partial facts.
   * @throws If strict checker collection fails or a compilation failure occurs while preparing checker sources.
   */
  async #collectFacts(selected?: ReadonlySet<string>): Promise<Map<string, NativeTypeFact[]>> {
    if (!this.#needsTypeFacts) {
      return new Map();
    }
    try {
      const backend = this.factsService();
      if (!backend) {
        if (!this.analysis) {
          throw new Error("Type facts required for this compilation are unavailable");
        }
        for (const source of this.#sources.values()) {
          this.#unavailable(source, "Semantic queries are disabled");
        }
        return new Map();
      }
      const project = this.project?.revision === this.#projectRevision ? this.project : undefined;
      const sources =
        project?.install(backend, this.#checkerSources(), this.options.typeFactsInputs) ??
        this.#checkerSources();
      if (project && !this.analysis) {
        return await this.#collectWithRetainedFacts(backend, project, sources, selected);
      }
      if (this.analysis) {
        if (project) {
          return await this.#collectAvailableWithRetainedFacts(
            backend,
            project,
            sources,
            this.analysis.unverified,
          );
        }
        const available = await backend.collectAvailable(
          sources,
          this.#assets(),
          this.options.typeFactsInputs,
        );
        this.analysis.unverified.push(...available.unverified);
        return available.facts;
      }
      return await backend.collect(sources, this.#assets(), this.options.typeFactsInputs);
    } catch (error) {
      if (!this.analysis || error instanceof CompilationFailure) {
        throw error;
      }
      for (const source of this.#sources.values()) {
        this.#unavailable(source, String(error));
      }
      return new Map();
    }
  }
}

/**
 * Decides whether a resolved dependency is loaded as source.
 *
 * @param host - Host whose `supports` and `typeFactsResolution` settings apply.
 * @param id - Full resolved host identity.
 * @returns `types` for declaration files, for package files when the host does not resolve
 * imports through the checker, and for files that the host or the default extension list rejects,
 * such as JSON. The checker supplies the types of all these files. Returns `source` otherwise.
 */
export function sourceSupport(
  host: Pick<CompilerHost, "supports" | "typeFactsResolution">,
  id: string,
): "source" | "types" {
  const name = cleanModuleId(id);
  // Build hosts can resolve runtime exports without identifying declaration files.
  // The checker supplies those package types.
  if (
    /\.d\.[cm]?ts$/.test(name) ||
    (!host.typeFactsResolution && /(?:^|[\\/])node_modules[\\/]/.test(name))
  ) {
    return "types";
  }
  if (!(host.supports?.(id) ?? /\.(?:[cm]?[jt]sx?|astro|svelte|vue)$/.test(name))) {
    return "types";
  }
  return "source";
}

/**
 * Selects imports needed to answer the current semantic demand.
 *
 * @param summary - Scanner summary for the source being traversed.
 * @param requested - Null for entry probes, `*` for a namespace demand, or a specific exported
 * name.
 * @returns Probe imports, imports for a matched export, or matching re-export demands. A namespace
 * demand conservatively retains all imports and re-exports. Undefined means that a name matches
 * none of these and needs the dependencies of the namespace demand.
 */
function semanticDependencies(
  summary: NativeModuleSummary,
  requested: string | null,
): { source: string; imported: string }[] | undefined {
  if (requested === null) {
    return summary.probeImports;
  }
  if (requested === "*") {
    return [...summary.imports, ...summary.reExports];
  }
  const selected = summary.exportImports.find((entry) => entry.name === requested);
  if (selected) {
    return selected.imports;
  }
  const reExports = summary.reExports.filter(
    (entry) => entry.exported === requested || entry.exported === "*",
  );
  return reExports.length > 0
    ? reExports.map((entry) => ({
        source: entry.source,
        imported: entry.exported === "*" ? requested : entry.imported,
      }))
    : undefined;
}

/**
 * Selects what an ordering request of one name leads to.
 *
 * @param summary - Scanner summary of the requested module.
 * @param imported - Imported name, or `*` for a namespace import.
 * @returns Whether the module's own CSS comes first, and the requests to follow in order.
 */
function orderingRequests(
  summary: NativeModuleSummary,
  imported: string,
): { declares: boolean; follow: { source: string; imported: string }[] } {
  if (imported !== "*") {
    const named = summary.reExports.find((entry) => entry.exported === imported);
    if (named) {
      return {
        declares: false,
        follow: [named],
      };
    }
  }
  // A named import that the module does not export itself comes from one of its `export *`
  // re-exports, so only those are followed. A module without any ESM export, such as a
  // CommonJS module, is treated as the declaring module.
  const own =
    imported === "*" ||
    summary.localExports.includes(imported) ||
    (summary.localExports.length === 0 && summary.reExports.length === 0);
  const declares = own && summary.macroImports > 0;
  return {
    declares,
    follow: [
      ...(own && !declares ? summary.orderingImports : []),
      ...(imported === "*"
        ? summary.reExports
        : summary.reExports
            .filter((entry) => entry.exported === "*")
            .map((entry) => ({
              source: entry.source,
              imported,
            }))),
    ],
  };
}

/**
 * Identifies a traversal demand.
 *
 * @param resolverId - Resolver identity of the demanded source.
 * @param requested - Null for the source's own probes, `*` for a namespace, or an export name.
 * @returns A key that differs for each pair.
 */
function demandKey(resolverId: string, requested: string | null): string {
  return JSON.stringify([resolverId, requested]);
}

/**
 * Creates a reference to a demand.
 *
 * @param source - Resolver identity of the demanded source.
 * @param requested - Null for the source's own probes, `*` for a namespace, or an export name.
 * @returns The reference with its {@link demandKey}.
 */
function demandReference(source: string, requested: string | null): DemandReference {
  return {
    key: demandKey(source, requested),
    source,
    requested,
  };
}

/**
 * Identifies a dependency record, as {@link ModuleGraph.reach} reports it.
 *
 * @param importer - Resolver identity of the importing source.
 * @param specifier - Authored module request.
 * @returns `importer` and `specifier` joined by a NUL character.
 */
export function observedKey(importer: string, specifier: string): string {
  return `${importer}\0${specifier}`;
}
