import type {
  NativeAssetRecord,
  NativeDesignSystemLoader,
  NativeModuleSummary,
  NativeProjectSession,
  NativeTypeFact,
  ProjectModuleOutput,
} from "@stillwind/native";
import {
  checkerEnvironment,
  prepareSource,
  type PreparedSource,
  type ProjectInput,
} from "@stillwind/projection";

import type {
  SemanticInputs,
  TypeFactSource,
  TypeFactsBackend,
  UnverifiedRange,
} from "../semantics/backend.ts";
import { loadSource, type CompilerHost } from "./host.ts";
import { sourceSupport } from "./module-graph.ts";

/** A prepared source, its scan results, and the inputs needed by the checker. */
interface CapturedSource {
  /** Owned copy of the prepared source. Callers must not mutate it. */
  source: PreparedSource;
  /** Scan results for the same source text. */
  summary: NativeModuleSummary;
  /** Resolved imports whose ranges use original UTF-8 byte offsets. */
  resolutions: NonNullable<TypeFactSource["resolutions"]>;
  /** Whether the host has tried to resolve every import in this source. */
  linked: boolean;
  /** Resolver domains whose answers for every import of this source match the stored links. */
  verified: Set<string | undefined>;
  /** Created on the first semantic query. Framework dependencies may fail to load. */
  checker?: TypeFactSource;
}

/** Prepared sources and the import links between them. */
export interface PreparedGraph {
  /** Prepared sources. */
  sources: PreparedSource[];
  /** Import links by importer resolver ID, authored specifier, and resolved ID. */
  dependencies: { importer: string; specifier: string; id: string }[];
}

/** Checker answers for the imports of one source. */
interface ImportAnswers {
  /** Whether every import of the source has been asked. */
  complete: boolean;
  /** Resolved identities keyed by authored specifier. Unresolved specifiers are absent. */
  resolved: Map<string, string>;
  /** Authored specifiers asked so far, including unresolved ones. Unused when `complete`. */
  asked: Set<string>;
}

/** Available facts collected for one source, with the ranges whose facts are unverified. */
interface AvailableFacts {
  /** Verified facts of the source. */
  facts: NativeTypeFact[];
  /** Ranges of the source whose facts could not be verified. */
  unverified: UnverifiedRange[];
}

/**
 * Two resolver domains resolved the same import to different source targets, so they cannot share
 * one project. Answers that analysis does not read, such as an external package and its runtime
 * file, may differ. The project keeps the answer that it stored first.
 */
export class ResolutionMismatchError extends Error {
  /** Full resolver ID of the importing source. */
  readonly importer: string;
  /** Authored module request whose resolution disagreed. */
  readonly specifier: string;
  /** Resolver domain whose answer differed from the stored answer. */
  readonly domain: string | undefined;

  /**
   * @param importer - Full resolver ID of the importing source.
   * @param specifier - Authored module request.
   * @param domain - Resolver domain whose answer differs from the stored answer.
   */
  constructor(importer: string, specifier: string, domain: string | undefined) {
    super(
      `Resolver domain ${String(domain)} resolves ${JSON.stringify(specifier)} from ${importer} differently`,
    );

    this.name = "ResolutionMismatchError";
    this.importer = importer;
    this.specifier = specifier;
    this.domain = domain;
  }
}

/**
 * Keeps prepared sources and checker inputs between analyses of one project.
 *
 * Hosts whose resolvers can answer differently, such as the client and server environments of one
 * bundler, can share a project when each host sets its own `resolverDomain`. The project stores the
 * first answer for an import, and every other domain checks that answer once before using it.
 */
export class CompilationProject {
  /** Sources keyed by normalized resolver ID. Windows paths ignore case. */
  readonly #sources = new Map<string, CapturedSource>();
  /** Collected facts keyed by normalized resolver ID. Present only when sources stay unchanged. */
  readonly #facts?: Map<string, NativeTypeFact[]> | undefined;
  /** Collected available facts and unverified ranges keyed by normalized resolver ID. */
  readonly #availableFacts?: Map<string, AvailableFacts> | undefined;
  /** Compiled module outputs cached for one fixed-source session and active design-system loader. */
  #compiledOutputs?:
    | {
        session: NativeProjectSession;
        loader: NativeDesignSystemLoader | undefined;
        outputs: Map<string, ProjectModuleOutput>;
      }
    | undefined;
  /**
   * Host import resolutions keyed by importer resolver ID and specifier. Present only when sources
   * stay unchanged.
   */
  readonly #imports?:
    | Map<
        string,
        {
          resolved: ReturnType<CompilerHost["resolve"]>;
          /** Resolver domains that produced the stored answer or whose own answer matched it. */
          domains: Set<string | undefined>;
        }
      >
    | undefined;
  /**
   * Checker answers for every import of the prepared sources, from the last round of {@link link}
   * in a revision. Later installations do not clear them.
   */
  #linked?: {
    /** Revision in which the answers were found. */
    revision: number;
    /** Resolved identities by authored specifier, keyed by importer resolver ID. */
    answers: ReadonlyMap<string, ReadonlyMap<string, string>>;
  };
  /**
   * Checker answers from the last linked revision before {@link edit} removed a source. {@link link}
   * reuses the answers that the edited text cannot change.
   */
  #carried?:
    | {
        /** Texts of the prepared sources in that revision, keyed by normalized resolver ID. */
        texts: ReadonlyMap<string, string>;
        /** Resolved identities by authored specifier, keyed by importer resolver ID. */
        answers: ReadonlyMap<string, ReadonlyMap<string, string>>;
        /** Collected available facts keyed by normalized resolver ID. */
        facts: ReadonlyMap<string, AvailableFacts>;
      }
    | undefined;
  /** Import answers cached per resolver ID for the currently installed checker inputs. */
  #resolutions?: Map<string, ImportAnswers> | undefined;
  /**
   * Export descriptions of sources that {@link invalidateFile} removed after a content change,
   * keyed by normalized resolver ID. Undefined records a source whose exports could not be
   * described. {@link keepsInterface} compares them with the reloaded sources.
   */
  readonly #interfaces = new Map<string, string | undefined>();
  /** Resolver IDs of sources that {@link invalidateFile} removed and {@link prepare} loads again. */
  readonly #reload = new Set<string>();
  /** Advances on invalidation so pending loads cannot publish old sources. */
  #revision = 0;
  /** Advances when sources or import links change so checker inputs are installed again. */
  #generation = 0;
  /**
   * Normalized identities, as {@link sourceKey} defines them, of files that CSS order traversals
   * scanned without retaining them as sources. They are not checker inputs.
   */
  readonly #orderingReads = new Set<string>();
  /** Maps that traversals share, and the revision that they belong to. */
  #traversals = {
    revision: 0,
    maps: new Map<string, Map<string, unknown>>(),
  };
  /** Prepares loaded inputs in place of `prepareSource`, for example from stored projections. */
  #prepareInput: (input: ProjectInput) => Promise<PreparedSource> = prepareSource;
  /** Last backend and inputs installed by this project. */
  #installed?:
    | {
        backend: TypeFactsBackend;
        generation: number;
        inputs?: SemanticInputs | undefined;
        sources: readonly TypeFactSource[];
      }
    | undefined;

  /**
   * Creates an empty project.
   *
   * @param fixedSources - True when no source text and no import resolution changes until
   * invalidation. The project then keeps collected facts and host import resolutions. With every
   * file that a source imports installed, the facts of a source depend only on its own text, so
   * other analyses can reuse them.
   */
  constructor(fixedSources = false) {
    this.#facts = fixedSources ? new Map() : undefined;
    this.#availableFacts = fixedSources ? new Map() : undefined;
    this.#imports = fixedSources ? new Map() : undefined;
  }

  /** Revision that a pending load must still match before it stores a source. */
  get revision(): number {
    return this.#revision;
  }

  /**
   * Returns a map that dependency and CSS order traversals share until the next invalidation. Every
   * change to a file advances the revision, so an entry never outlives the text that it was derived
   * from.
   *
   * @param name - Name of the map. Include the resolver domain when the entries depend on import
   * resolution.
   * @returns The map for the current revision. Callers store only values derived from module text
   * and import resolution.
   */
  traversalCache<T>(name: string): Map<string, T> {
    if (this.#traversals.revision !== this.#revision) {
      this.#traversals = {
        revision: this.#revision,
        maps: new Map(),
      };
    }
    let map = this.#traversals.maps.get(name);
    if (!map) {
      this.#traversals.maps.set(name, (map = new Map()));
    }
    return map as Map<string, T>;
  }

  /**
   * Finds a source prepared since its last invalidation.
   *
   * @param id - Full resolver ID. Windows path spelling may differ in case or slashes.
   * @returns The shared source, or undefined when it has not been prepared. Do not mutate it.
   */
  source(id: string): PreparedSource | undefined {
    return this.#sources.get(sourceKey(id))?.source;
  }

  /**
   * Collects the prepared sources that editor bindings may read: sources with macro imports, assets,
   * or lint comments, and every source connected to one of them through stored import links in
   * either direction.
   *
   * @returns The sources in no particular order and their links whose authored specifier is known.
   * The sources are the project's owned copies. Do not mutate them.
   */
  preparedGraph(): PreparedGraph {
    const linked = new Map<string, Set<string>>();
    const link = (from: string, to: string) => {
      const targets = linked.get(from);
      if (targets) {
        targets.add(to);
      } else {
        linked.set(from, new Set([to]));
      }
    };
    const relevant = new Set<string>();
    for (const [key, record] of this.#sources) {
      const { summary } = record;
      if (
        summary.macroImports > 0 ||
        summary.assets.length > 0 ||
        summary.lintComments.length > 0
      ) {
        relevant.add(key);
      }
      for (const resolution of record.resolutions) {
        const target = sourceKey(resolution.id);
        if (this.#sources.has(target)) {
          link(key, target);
          link(target, key);
        }
      }
    }
    const pending = [...relevant];
    while (pending.length > 0) {
      for (const next of linked.get(pending.pop()!) ?? []) {
        if (!relevant.has(next)) {
          relevant.add(next);
          pending.push(next);
        }
      }
    }
    const graph: PreparedGraph = { sources: [], dependencies: [] };
    for (const key of relevant) {
      const record = this.#sources.get(key)!;
      graph.sources.push(record.source);
      const specifiers = new Map(
        record.summary.moduleSpecifiers.map((item) => [`${item.start}:${item.end}`, item.source]),
      );
      for (const resolution of record.resolutions) {
        const specifier = specifiers.get(`${resolution.start}:${resolution.end}`);
        if (specifier !== undefined) {
          graph.dependencies.push({
            importer: record.source.resolverId,
            specifier,
            id: resolution.id,
          });
        }
      }
    }
    return graph;
  }

  /** Returns the normalized identities of the prepared sources, as {@link sourceKey} defines them. */
  sourceKeys(): string[] {
    return [...this.#sources.keys()];
  }

  /**
   * Records a file that a CSS order traversal read without retaining it as a source.
   *
   * @param id - Full resolver ID of the file.
   */
  recordOrderingRead(id: string): void {
    this.#orderingReads.add(sourceKey(id));
  }

  /**
   * Returns the normalized identities of files that only CSS order traversals read, as
   * {@link sourceKey} defines them. A full {@link invalidate} clears them.
   */
  orderingReadKeys(): string[] {
    return [...this.#orderingReads];
  }

  /**
   * Returns the candidates that the local scans of the prepared sources found, so that plugins
   * can define them together.
   *
   * @param known - Scans whose candidates are left out. Every scan of the project is added to it,
   * so repeated calls with the same set return only the candidates of new or changed sources.
   * @returns Candidates and variant prefixes, possibly repeated.
   */
  candidates(known?: WeakSet<NativeModuleSummary>): string[] {
    const candidates: string[] = [];
    for (const { summary } of this.#sources.values()) {
      if (known?.has(summary)) {
        continue;
      }
      known?.add(summary);
      candidates.push(...summary.candidates);
    }
    return candidates;
  }

  /**
   * Finds the scan results for a prepared source.
   *
   * @param source - Source whose text has not changed since preparation.
   * @returns Shared scan results, or undefined when the source is not retained. Do not mutate them.
   */
  summary(source: PreparedSource): NativeModuleSummary | undefined {
    const record = this.#sources.get(sourceKey(source.resolverId));
    return record?.source.document.code === source.document.code ? record.summary : undefined;
  }

  /**
   * Finds facts that an earlier analysis collected for a checker source.
   *
   * @param source - Checker source that {@link install} returned.
   * @returns Shared facts, or undefined when they are not kept. Do not mutate them.
   */
  facts(source: TypeFactSource): readonly NativeTypeFact[] | undefined {
    return this.#facts?.get(sourceKey(source.resolverId));
  }

  /**
   * Keeps collected facts for reuse when the project was created with fixed sources.
   *
   * @param source - Checker source that {@link install} returned for the current revision.
   * @param facts - Complete facts that the checker collected for that source.
   */
  retainFacts(source: TypeFactSource, facts: NativeTypeFact[]): void {
    this.#facts?.set(sourceKey(source.resolverId), facts);
  }

  /**
   * Finds available facts and unverified ranges that an earlier analysis collected for a source.
   *
   * @param source - Checker source that {@link install} returned.
   * @returns Shared facts and unverified ranges, or undefined when they are not kept.
   */
  availableFacts(source: Pick<TypeFactSource, "resolverId">): Readonly<AvailableFacts> | undefined {
    return this.#availableFacts?.get(sourceKey(source.resolverId));
  }

  /**
   * Keeps collected available facts and unverified ranges for reuse when sources are fixed.
   *
   * @param source - Checker source that {@link install} returned for the current revision, or a
   * prepared source whose facts an earlier run collected with the same text of the source and of
   * every source that it imports.
   * @param facts - Verified facts collected for that source.
   * @param unverified - Unverified ranges collected for that source.
   */
  retainAvailableFacts(
    source: Pick<TypeFactSource, "resolverId">,
    facts: NativeTypeFact[],
    unverified: UnverifiedRange[],
  ): void {
    this.#availableFacts?.set(sourceKey(source.resolverId), { facts, unverified });
  }

  /**
   * Finds a compiled module output cached for the same session and active design-system loader.
   *
   * @param session - Session that compiled the output.
   * @param loader - Design-system loader that the session used.
   * @param moduleId - Full compiler module identity.
   * @returns A copy that the caller may change, or undefined when no clean output is kept.
   */
  compiledOutput(
    session: NativeProjectSession,
    loader: NativeDesignSystemLoader | undefined,
    moduleId: string,
  ): ProjectModuleOutput | undefined {
    if (!this.#availableFacts) {
      return undefined;
    }
    if (this.#compiledOutputs?.session !== session || this.#compiledOutputs.loader !== loader) {
      return undefined;
    }
    const output = this.#compiledOutputs.outputs.get(moduleId);
    return output && structuredClone(output);
  }

  /**
   * Stores a copy of a clean compiled module output for reuse by later analyses in the same
   * fixed-source revision. Outputs with diagnostics are not kept.
   *
   * @param session - Session that compiled the output.
   * @param loader - Design-system loader that the session used.
   * @param output - Output before analysis records its reports. Later changes do not affect the copy.
   */
  retainCompiledOutput(
    session: NativeProjectSession,
    loader: NativeDesignSystemLoader | undefined,
    output: ProjectModuleOutput,
  ): void {
    if (!this.#availableFacts || output.diagnostics.length > 0) {
      return;
    }
    if (this.#compiledOutputs?.session !== session || this.#compiledOutputs.loader !== loader) {
      this.#compiledOutputs = { session, loader, outputs: new Map() };
    }
    this.#compiledOutputs.outputs.set(output.moduleId, structuredClone(output));
  }

  /**
   * Tests whether `fromResolverId` transitively reaches `targetResolverId` through stored import links.
   *
   * @param fromResolverId - Resolver ID of the importing source to start from.
   * @param targetResolverId - Resolver ID of the source to find.
   * @returns Whether a chain of one or more stored links leads to the target. Links of sources that
   * are not prepared are not followed.
   */
  reaches(fromResolverId: string, targetResolverId: string): boolean {
    const targetKey = sourceKey(targetResolverId);
    const visited = new Set<string>();
    const stack = [sourceKey(fromResolverId)];
    while (stack.length > 0) {
      const current = stack.pop()!;
      if (visited.has(current)) {
        continue;
      }
      visited.add(current);
      const record = this.#sources.get(current);
      if (!record) {
        continue;
      }
      for (const resolution of record.resolutions) {
        const next = sourceKey(resolution.id);
        if (next === targetKey) {
          return true;
        }
        if (!visited.has(next)) {
          stack.push(next);
        }
      }
    }
    return false;
  }

  /**
   * Stores a source and its successful scan results, copying the source before retaining it.
   *
   * @param source - Source passed to the scanner.
   * @param summary - Successful scan results for that source. Do not mutate them after this call.
   * @param revision - Revision captured before loading. Defaults to the current revision.
   * Old revisions and sources already stored under the same ID have no effect.
   */
  retain(source: PreparedSource, summary: NativeModuleSummary, revision = this.#revision): void {
    if (revision !== this.#revision || this.#sources.has(sourceKey(source.resolverId))) {
      return;
    }
    source = structuredClone(source);
    this.#sources.set(sourceKey(source.resolverId), {
      source,
      summary,
      linked: false,
      verified: new Set(),
      resolutions: [],
    });
    this.#changed();
  }

  /**
   * Resolves an import through the host. A project with fixed sources asks the host once for each
   * importer, specifier, and resolver domain.
   *
   * @param host - Host that resolves the import. Its `resolverDomain` selects the domain.
   * @param specifier - Authored module request.
   * @param importer - Full resolver ID of the importing source.
   * @returns The stored answer. A failed resolution is not kept.
   * @throws If the host resolution fails, or a ResolutionMismatchError if the host's domain
   * resolves the import to a source target that differs from the stored answer.
   */
  resolveImport(
    host: CompilerHost,
    specifier: string,
    importer: string,
  ): ReturnType<CompilerHost["resolve"]> {
    if (!this.#imports) {
      return host.resolve(specifier, importer, { skipSelf: true });
    }
    const key = `${importer}\0${specifier}`;
    const domain = host.resolverDomain;
    const entry = this.#imports.get(key);
    if (!entry) {
      const resolved = host.resolve(specifier, importer, { skipSelf: true });
      this.#imports.set(key, { resolved, domains: new Set([domain]) });
      resolved.catch(() => this.#imports?.delete(key));
      return resolved;
    }
    if (entry.domains.has(domain)) {
      return entry.resolved;
    }
    return Promise.all([
      entry.resolved,
      host.resolve(specifier, importer, { skipSelf: true }),
    ]).then(([stored, own]) => {
      // Analysis reads only source targets. A package that SSR externalizes and the client
      // resolves to a runtime file gives the same analysis, because the checker supplies its types.
      if (analyzedTarget(host, stored) !== analyzedTarget(host, own)) {
        throw new ResolutionMismatchError(importer, specifier, domain);
      }
      entry.domains.add(domain);
      return stored;
    });
  }

  /**
   * Loads and scans targets together, then resolves the imports of the sources that the targets
   * reach through the host. Sources that the targets do not reach keep their links, and stay
   * unlinked or unverified for this host's domain until a later call reaches them.
   * Analysis retries failed loads and scans so it can report each target's own error.
   *
   * @param ids - Full resolver IDs of the targets to prepare.
   * @param host - Host used by later analysis of these targets.
   * @param session - Initialized native session that will analyze the prepared sources.
   * @returns Completion of preparation. Invalidation stops old work from storing results.
   * @throws If host import resolution fails. Source loading and scan failures are left for analysis.
   */
  async prepare(
    ids: readonly string[],
    host: CompilerHost,
    session: NativeProjectSession,
  ): Promise<void> {
    const revision = this.#revision;
    const reload = [...this.#reload];
    this.#reload.clear();
    await Promise.allSettled(
      [...reload, ...ids].map((id) => this.#load(id, host, session, revision)),
    );
    if (revision !== this.#revision) {
      for (const id of reload) {
        this.#reload.add(id);
      }
      return;
    }
    const domain = host.resolverDomain;
    // Only sources that the targets reach are linked or verified. Another domain can hold a
    // source that this domain cannot resolve, for example Astro middleware that imports a
    // server-only virtual module while the client environment compiles an island.
    const pending = ids.map(sourceKey);
    const visited = new Set<string>();
    for (let key = pending.pop(); key !== undefined; key = pending.pop()) {
      const record = this.#sources.get(key);
      if (!record || visited.has(key)) {
        continue;
      }
      visited.add(key);
      const { source, summary } = record;
      if (record.linked && record.verified.has(domain)) {
        pending.push(...record.resolutions.map((resolution) => sourceKey(resolution.id)));
        continue;
      }
      if (record.linked) {
        // Another domain stored these links. Checking each import throws when this domain
        // resolves it differently.
        await Promise.all(
          summary.moduleSpecifiers.map((specifier) =>
            this.resolveImport(host, specifier.source, source.resolverId),
          ),
        );
        if (revision !== this.#revision) {
          return;
        }
        record.verified.add(domain);
        pending.push(...record.resolutions.map((resolution) => sourceKey(resolution.id)));
        continue;
      }
      const resolutions = await Promise.all(
        summary.moduleSpecifiers.map(async (specifier) => {
          const resolved = await this.resolveImport(host, specifier.source, source.resolverId);
          const target = analyzedTarget(host, resolved);
          if (target === undefined) {
            return undefined;
          }
          await this.#load(target, host, session, revision).catch(() => {});
          return {
            id: this.source(target)?.resolverId ?? target,
            start: specifier.start,
            end: specifier.end,
          };
        }),
      );
      if (revision !== this.#revision) {
        return;
      }
      record.linked = true;
      record.verified.add(domain);
      this.#setResolutions(
        record,
        resolutions.filter((value) => value !== undefined),
      );
      pending.push(...record.resolutions.map((resolution) => sourceKey(resolution.id)));
    }
  }

  /**
   * Removes changed sources and clears all import links and cached resolution answers.
   *
   * @param ids - One changed resolver ID or several IDs. Omission removes every source.
   * Advances the revision so pending loads cannot restore the removed sources.
   */
  invalidate(ids?: string | Iterable<string>): void {
    this.#revision++;
    this.#carried = undefined;
    this.#facts?.clear();
    this.#availableFacts?.clear();
    this.#compiledOutputs = undefined;
    this.#imports?.clear();
    this.#interfaces.clear();
    if (ids === undefined) {
      this.#sources.clear();
      this.#reload.clear();
      this.#orderingReads.clear();
    } else {
      for (const id of typeof ids === "string" ? [ids] : ids) {
        this.#sources.delete(sourceKey(id));
      }
    }
    for (const record of this.#sources.values()) {
      record.resolutions = [];
      if (record.checker) {
        record.checker.resolutions = record.resolutions;
      }
      record.linked = false;
      record.verified.clear();
    }
    this.#changed();
  }

  /**
   * Removes every source read from a file, including query-qualified sources, and clears every
   * collected fact. The next {@link prepare} call loads the removed sources again.
   *
   * A content change keeps the import links of other sources, because their resolved targets
   * keep the same IDs. Adding or removing a file can change any resolution, so it also clears
   * all import links and cached resolution answers.
   *
   * @param file - Absolute path of a file that changed, was added, or was removed. A file that
   * no source reads still clears the facts, because the checker reads unprepared files from disk.
   * @param entry - Whether the file was added or removed rather than changed.
   */
  invalidateFile(file: string, entry: boolean): void {
    const key = sourceKey(file);
    const removed = this.sourceKeys().filter((id) => id === key || id.startsWith(`${key}?`));
    for (const id of removed) {
      this.#reload.add(this.#sources.get(id)!.source.resolverId);
    }
    if (entry) {
      this.invalidate(removed);
      return;
    }
    for (const id of removed) {
      this.#interfaces.set(id, this.#imported(id) ? this.#describe(id) : undefined);
    }
    this.#carried = undefined;
    this.#removeChanged(key, removed);
  }

  /**
   * Removes every source read from a file whose text changed in a buffer or on disk, and keeps the
   * import links of the other sources. The next {@link link} call reuses the import answers of
   * unchanged sources, and the facts of sources that do not import the file directly or indirectly.
   * The reused facts do not cover global declarations and module augmentations in the file.
   *
   * Call it only when no file was added or removed since the last invalidation, because the reused
   * answers assume that unchanged imports resolve to the same files.
   *
   * @param file - Absolute path of a prepared source, of a stylesheet, or of a file that no analysis
   * has read. Pass
   * any other file to {@link invalidate}, because the facts of every source can depend on it, for
   * example on an ambient declaration file.
   */
  edit(file: string): void {
    const key = sourceKey(file);
    const removed = this.sourceKeys().filter((id) => id === key || id.startsWith(`${key}?`));
    // An edit can arrive before the previous edit is linked. The older answers then stay, because
    // link compares their texts with the texts of its own revision.
    if (this.#availableFacts && this.#linked?.revision === this.#revision) {
      this.#carried = {
        texts: new Map([...this.#sources].map(([id, record]) => [id, record.source.document.code])),
        answers: this.#linked.answers,
        facts: new Map(this.#availableFacts),
      };
    }
    this.#interfaces.clear();
    this.#removeChanged(key, removed);
  }

  /**
   * Removes the sources of a changed file with every fact and output, and advances the revision.
   *
   * @param key - Normalized identity of the changed file.
   * @param removed - Normalized resolver IDs of the prepared sources that read the file.
   */
  #removeChanged(key: string, removed: readonly string[]): void {
    this.#revision++;
    this.#facts?.clear();
    this.#availableFacts?.clear();
    this.#compiledOutputs = undefined;
    for (const importKey of this.#imports?.keys() ?? []) {
      const importer = sourceKey(importKey.slice(0, importKey.indexOf("\0")));
      if (importer === key || importer.startsWith(`${key}?`)) {
        this.#imports?.delete(importKey);
      }
    }
    for (const id of removed) {
      this.#sources.delete(id);
    }
    if (removed.length > 0) {
      this.#changed();
    }
  }

  /**
   * Tests whether every source read from a changed file exposes the same exports as before the
   * last {@link invalidateFile} call for that file. When it does, the facts and scans that other
   * sources read from it are unchanged, so analyses of those sources may be kept.
   *
   * Call it after the reloaded sources were prepared again. The result does not cover checker
   * diagnostics of the other sources, global declarations that the file adds, or module
   * augmentation.
   *
   * @param file - Absolute path passed to {@link invalidateFile} with `entry` false.
   * @param backend - Backend for later queries. Receives the current inputs if they changed.
   * @param inputs - File overlays and ambient declarations of the current analyses.
   * @returns False when no source was removed, a removed source is not prepared again, another
   * source did not import it, or the backend cannot describe its exports before and after.
   * @throws If checker input installation fails.
   */
  keepsInterface(file: string, backend: TypeFactsBackend, inputs?: SemanticInputs): boolean {
    const key = sourceKey(file);
    const ids = [...this.#interfaces.keys()].filter((id) => id === key || id.startsWith(`${key}?`));
    if (ids.length === 0 || ids.some((id) => !this.#sources.has(id))) {
      return false;
    }
    this.install(backend, [], inputs);
    return ids.every((id) => {
      const before = this.#interfaces.get(id);
      return before !== undefined && before === this.#describe(id);
    });
  }

  /**
   * Tests whether another prepared source has a resolved import of a source.
   *
   * @param id - Normalized resolver ID of a prepared source.
   */
  #imported(id: string): boolean {
    const resolverId = this.#sources.get(id)?.source.resolverId;
    return [...this.#sources.values()].some((record) =>
      record.resolutions.some((resolution) => resolution.id === resolverId),
    );
  }

  /**
   * Describes the exports of a source in the installed checker inputs and its declaration
   * metadata.
   *
   * @param id - Normalized resolver ID of a prepared source.
   * @returns Undefined when the installed inputs do not contain the current source or the backend
   * cannot describe its exports.
   */
  #describe(id: string): string | undefined {
    const record = this.#sources.get(id);
    const installed = this.#installed;
    if (!record || installed?.generation !== this.#generation) {
      return undefined;
    }
    const exports = installed.backend.exportInterface?.(record.source.resolverId);
    if (exports === undefined) {
      return undefined;
    }
    const assets = record.summary.assets.map(({ identity, metadata }) => ({ identity, metadata }));
    return `${JSON.stringify(assets)}
${exports}`;
  }

  /**
   * Installs prepared checker inputs when their sources, import links, or supplied files change.
   *
   * @param backend - Backend used by later queries. Receives inputs if it supports setProjectSources.
   * @param sources - Sources requested by the current analysis, with any known import resolutions.
   * @param inputs - File overlays and ambient declarations for these sources.
   * @returns Shared checker sources in the requested order. Do not mutate them.
   * @throws If a requested source's checker environment or backend installation fails.
   * Other sources with unavailable framework dependencies are left out of the installed inputs.
   */
  install(
    backend: TypeFactsBackend,
    sources: readonly TypeFactSource[],
    inputs?: SemanticInputs,
  ): TypeFactSource[] {
    const requested = sources.map((source) => {
      const record = this.#sources.get(sourceKey(source.resolverId));
      if (!record) {
        return source;
      }
      const checker = this.#checkerSource(record);
      if (!record.linked) {
        const resolutions = new Map(
          record.resolutions.map((item) => [`${item.start}:${item.end}`, item]),
        );
        for (const item of source.resolutions ?? []) {
          const target = this.source(item.id);
          if (target) {
            resolutions.set(`${item.start}:${item.end}`, { ...item, id: target.resolverId });
          }
        }
        this.#setResolutions(record, [...resolutions.values()]);
      }
      return checker;
    });
    // The inventory below creates checker inputs for every prepared source, so it is built only
    // when the backend needs a new installation.
    if (
      this.#installed?.backend === backend &&
      this.#installed.generation === this.#generation &&
      sameFiles(this.#installed.inputs?.overlayFiles, inputs?.overlayFiles) &&
      sameFiles(this.#installed.inputs?.ambientDeclarations, inputs?.ambientDeclarations)
    ) {
      return requested;
    }
    const all = new Map<string, TypeFactSource>();
    for (const [id, record] of this.#sources) {
      try {
        all.set(id, this.#checkerSource(record));
      } catch {
        // Optional inventory entries must not require a framework checker environment for other targets.
      }
    }
    for (const source of requested) {
      all.set(sourceKey(source.resolverId), source);
    }
    const inventory = [...all.values()].sort((a, b) => {
      const left = sourceKey(a.resolverId);
      const right = sourceKey(b.resolverId);
      return left < right ? -1 : left > right ? 1 : 0;
    });
    backend.setProjectSources?.(inventory, this.assets(), inputs);
    this.#installed = { backend, generation: this.#generation, inputs, sources: inventory };
    this.#resolutions = undefined;
    return requested;
  }

  /**
   * @returns Declarations grouped by module ID. The arrays belong to the retained scans.
   */
  assets(): ReadonlyMap<string, readonly NativeAssetRecord[]> {
    return new Map(
      [...this.#sources.values()].map(({ source, summary }) => [source.moduleId, summary.assets]),
    );
  }

  /**
   * Resolves imports and caches the answers until checker inputs change.
   *
   * @param backend - Backend that resolves imports. Backends without setProjectSources query only sources.
   * @param sources - Sources requested by the current analysis, with any known import resolutions.
   * @param inputs - File overlays and ambient declarations for this analysis.
   * @param specifiers - Authored specifiers to resolve in each source. Undefined resolves every import.
   * The result may also contain answers for other specifiers.
   * @returns Shared maps from resolver ID to authored specifier and resolved ID. Do not mutate them.
   * @throws If checker input preparation, installation, or import resolution fails.
   */
  async resolve(
    backend: TypeFactsBackend,
    sources: readonly TypeFactSource[],
    inputs?: SemanticInputs,
    specifiers?: ReadonlySet<string>,
  ): Promise<ReadonlyMap<string, ReadonlyMap<string, string>>> {
    if (!backend.setProjectSources) {
      const onlySpecifiers = specifiers
        ? new Map(sources.map((source) => [source.resolverId, specifiers]))
        : undefined;
      return backend.resolveModules(sources, this.assets(), inputs, onlySpecifiers);
    }
    const requested = this.install(backend, sources, inputs);
    const cache = this.#resolutions ?? new Map<string, ImportAnswers>();
    const missing: TypeFactSource[] = [];
    const onlySpecifiers = specifiers ? new Map<string, Set<string>>() : undefined;
    for (const source of requested) {
      const answers = cache.get(source.resolverId);
      if (answers?.complete) {
        continue;
      }
      if (!specifiers || !onlySpecifiers) {
        missing.push(source);
        continue;
      }
      const unasked = new Set(
        [...specifiers].filter((specifier) => !answers?.asked.has(specifier)),
      );
      if (unasked.size > 0) {
        missing.push(source);
        onlySpecifiers.set(source.resolverId, unasked);
      }
    }
    if (missing.length > 0) {
      const generation = this.#generation;
      const resolved = await backend.resolveModules(missing, this.assets(), inputs, onlySpecifiers);
      if (generation !== this.#generation) {
        return resolved;
      }
      for (const source of missing) {
        let answers = cache.get(source.resolverId);
        if (!answers) {
          answers = { complete: false, resolved: new Map(), asked: new Set() };
          cache.set(source.resolverId, answers);
        }
        for (const [specifier, id] of resolved.get(source.resolverId) ?? []) {
          answers.resolved.set(specifier, id);
        }
        const asked = onlySpecifiers?.get(source.resolverId);
        if (asked) {
          for (const specifier of asked) {
            answers.asked.add(specifier);
          }
        } else {
          answers.complete = true;
        }
      }
      this.#resolutions = cache;
    }
    const result = new Map<string, ReadonlyMap<string, string>>();
    for (const source of requested) {
      const answers = cache.get(source.resolverId);
      if (answers) {
        result.set(source.resolverId, answers.resolved);
      }
    }
    return result;
  }

  /**
   * Replaces the preparation of the sources that this project loads, for example to reuse stored
   * projections.
   *
   * @param prepare - Returns the source that `prepareSource` returns for the input. Omission
   * restores `prepareSource`.
   */
  usePreparation(prepare: (input: ProjectInput) => Promise<PreparedSource> = prepareSource): void {
    this.#prepareInput = prepare;
  }

  /**
   * Finds the checker answers that {@link resolve} keeps for every import of a source.
   *
   * @param backend - Backend that later queries use.
   * @param resolverId - Resolver identity of a prepared source.
   * @param inputs - File overlays and ambient declarations of the current analysis.
   * @returns Shared answers keyed by authored specifier, or undefined when the source's imports
   * were not all resolved for the installed checker inputs, or `backend` or `inputs` differ from
   * the installed ones. Do not mutate the map.
   */
  resolvedImports(
    backend: TypeFactsBackend,
    resolverId: string,
    inputs?: SemanticInputs,
  ): ReadonlyMap<string, string> | undefined {
    const linked =
      this.#linked?.revision === this.#revision ? this.#linked.answers.get(resolverId) : undefined;
    if (linked) {
      return linked;
    }
    const answers = this.#resolutions?.get(resolverId);
    const installed = this.#installed;
    if (
      !answers?.complete ||
      installed?.backend !== backend ||
      installed.generation !== this.#generation ||
      !sameFiles(installed.inputs?.overlayFiles, inputs?.overlayFiles) ||
      !sameFiles(installed.inputs?.ambientDeclarations, inputs?.ambientDeclarations)
    ) {
      return undefined;
    }
    return answers.resolved;
  }

  /**
   * Finds the answers that the last {@link link} in this revision found for a source.
   *
   * @param id - Resolver identity of a prepared source.
   * @returns Resolved identities keyed by authored specifier, or undefined when link has not run in
   * this revision or did not answer the source. Do not mutate the map.
   */
  linkedImports(id: string): ReadonlyMap<string, string> | undefined {
    return this.#linked?.revision === this.#revision ? this.#linked.answers.get(id) : undefined;
  }

  /**
   * Collects prepared sources and every prepared source that they import, directly or indirectly.
   * The checker types of a source can depend on any of them, while the other files that it reads
   * are not prepared sources.
   *
   * @param ids - Resolver identities of prepared sources.
   * @returns Prepared sources keyed by resolver identity, including `ids`, or undefined when
   * {@link link} has not run in this revision or a source in the closure is not prepared or has no
   * answers from it, so that its imports are unknown.
   */
  importClosure(ids: Iterable<string>): Map<string, PreparedSource> | undefined {
    if (this.#linked?.revision !== this.#revision) {
      return undefined;
    }
    const closure = new Map<string, PreparedSource>();
    const pending = [...ids];
    for (let id = pending.pop(); id !== undefined; id = pending.pop()) {
      if (closure.has(id)) {
        continue;
      }
      const record = this.#sources.get(sourceKey(id));
      const answers = this.#linked.answers.get(id);
      if (!record || !answers) {
        return undefined;
      }
      closure.set(id, record.source);
      for (const target of [
        ...answers.values(),
        ...record.resolutions.map((resolution) => resolution.id),
      ]) {
        const prepared = this.source(target);
        if (prepared) {
          pending.push(prepared.resolverId);
        }
      }
    }
    return closure;
  }

  /**
   * Resolves the imports of every prepared source, and loads and scans the sources that they
   * resolve to, until no new source is found. Each round asks the checker once for the sources
   * without known answers, while traversal that finds the sources one at a time changes the checker
   * inputs once for each new source. A loaded source keeps the answers of the other sources,
   * because the checker reads a file that is not loaded from the disk. The first round usually
   * covers every source, because {@link #discover} loads the sources that the host can find.
   * Afterwards, {@link resolvedImports} and {@link importClosure} answer every import of the
   * prepared sources.
   *
   * @param backend - Returns the backend that resolves imports. It is called only when a source has
   * no known answers.
   * @param host - Host that loads the sources and decides which identities are loaded as source.
   * @param session - Initialized session used to scan loaded sources.
   * @param inputs - File overlays and ambient declarations of the analyses that follow.
   * @param known - Returns answers that an earlier run found for a source with the same text, or
   * undefined to ask the checker.
   * @returns Completion of linking. Invalidation stops the rounds, and a missing backend leaves the
   * sources unlinked. Load and scan failures are left for the analysis that reaches the source.
   * @throws If checker input preparation, installation, or import resolution fails.
   */
  async link(
    backend: () => TypeFactsBackend | undefined,
    host: CompilerHost,
    session: NativeProjectSession,
    inputs?: SemanticInputs,
    known?: (source: PreparedSource) => ReadonlyMap<string, string> | undefined,
  ): Promise<void> {
    const revision = this.#revision;
    const attempted = new Set<string>();
    const answers = new Map<string, ReadonlyMap<string, string>>();
    const asked = new Set<string>();
    const discovered = new Set<string>();
    await this.#discover(host, session, revision, discovered, known);
    if (revision !== this.#revision) {
      return;
    }
    for (;;) {
      const unknown: TypeFactSource[] = [];
      for (const record of this.#sources.values()) {
        const id = record.source.resolverId;
        if (answers.has(id) || asked.has(id)) {
          continue;
        }
        const kept = known?.(record.source) ?? this.#carriedImports(record.source);
        if (kept) {
          answers.set(id, kept);
          continue;
        }
        try {
          unknown.push(this.#checkerSource(record));
        } catch {
          asked.add(id);
        }
      }
      if (unknown.length > 0) {
        const service = backend();
        if (!service) {
          return;
        }
        const resolved = await this.resolve(service, unknown, inputs);
        if (revision !== this.#revision) {
          return;
        }
        for (const source of unknown) {
          asked.add(source.resolverId);
          const found = resolved.get(source.resolverId);
          if (found) {
            answers.set(source.resolverId, found);
          }
        }
      }
      const targets = new Set<string>();
      for (const resolved of answers.values()) {
        for (const id of resolved.values()) {
          if (!attempted.has(id) && !this.source(id) && sourceSupport(host, id) === "source") {
            targets.add(id);
          }
        }
      }
      if (targets.size === 0) {
        this.#linked = { revision, answers };
        this.#restoreFacts();
        return;
      }
      for (const id of targets) {
        attempted.add(id);
      }
      await Promise.allSettled([...targets].map((id) => this.#load(id, host, session, revision)));
      // The checker does not name the component files that a loaded source imports.
      await this.#discover(host, session, revision, discovered, known);
      if (revision !== this.#revision) {
        return;
      }
    }
  }

  /**
   * Finds the import answers that {@link edit} kept for a source with the same text.
   *
   * @param source - Prepared source.
   * @returns Resolved identities keyed by authored specifier, or undefined without kept answers.
   */
  #carriedImports(source: PreparedSource): ReadonlyMap<string, string> | undefined {
    const carried = this.#carried;
    return carried?.texts.get(sourceKey(source.resolverId)) === source.document.code
      ? carried.answers.get(source.resolverId)
      : undefined;
  }

  /**
   * Restores the facts that {@link edit} kept for each source whose import closure is unchanged.
   * The checker types of a source can depend on every source in its closure, so a changed source,
   * and a source whose imports have no answers, also exclude each source that imports them.
   * Call it when {@link link} has answered the current revision.
   */
  #restoreFacts(): void {
    const carried = this.#carried;
    if (!carried || !this.#availableFacts || !this.#linked) {
      return;
    }
    const importers = new Map<string, string[]>();
    const pending: string[] = [];
    for (const [key, record] of this.#sources) {
      const answers = this.#linked.answers.get(record.source.resolverId);
      if (!answers || carried.texts.get(key) !== record.source.document.code) {
        pending.push(key);
      }
      for (const target of [
        ...(answers?.values() ?? []),
        ...record.resolutions.map((resolution) => resolution.id),
      ]) {
        const id = sourceKey(target);
        const list = importers.get(id);
        if (list) {
          list.push(key);
        } else {
          importers.set(id, [key]);
        }
      }
    }
    const changed = new Set<string>();
    for (let key = pending.pop(); key !== undefined; key = pending.pop()) {
      if (!changed.has(key)) {
        changed.add(key);
        pending.push(...(importers.get(key) ?? []));
      }
    }
    for (const [key, facts] of carried.facts) {
      if (this.#sources.has(key) && !changed.has(key) && !this.#availableFacts.has(key)) {
        this.#availableFacts.set(key, facts);
      }
    }
  }

  /**
   * Loads and scans the sources that the prepared sources reach through `host.resolveOrdering`.
   *
   * Each query of the checker after a new source replaces its snapshot, so loading the sources
   * before the first query saves these replacements. The host's answers only select sources to
   * load. The checker still answers every import, and it finds the sources that this method misses.
   *
   * @param host - Host that resolves imports and loads sources. Without `resolveOrdering`, nothing
   * is loaded.
   * @param session - Initialized session used to scan loaded sources.
   * @param revision - Revision captured before loading. A newer revision stops the search.
   * @param visited - Resolver identities whose imports earlier calls followed. This call adds the
   * sources that it follows.
   * @param known - Returns the answers of an earlier run for a source, which replace the host's
   * answers.
   * @returns Completion of the search. Resolution, load, and scan failures are ignored.
   */
  async #discover(
    host: CompilerHost,
    session: NativeProjectSession,
    revision: number,
    visited: Set<string>,
    known?: (source: PreparedSource) => ReadonlyMap<string, string> | undefined,
  ): Promise<void> {
    if (!host.resolveOrdering) {
      return;
    }
    const attempted = new Set<string>();
    while (revision === this.#revision) {
      const targets = new Set<string>();
      const resolutions: Promise<void>[] = [];
      for (const { source, summary } of this.#sources.values()) {
        const importer = source.resolverId;
        if (visited.has(importer)) {
          continue;
        }
        visited.add(importer);
        const answers = known?.(source) ?? this.#carriedImports(source);
        if (answers) {
          for (const id of answers.values()) {
            targets.add(id);
          }
          continue;
        }
        for (const specifier of new Set(summary.moduleSpecifiers.map((item) => item.source))) {
          resolutions.push(
            host.resolveOrdering(specifier, importer).then(
              (resolved) => {
                // The checker can read a JavaScript file through a declaration file beside it. It
                // names the JavaScript files that it reads itself.
                if (resolved && !resolved.external && !/\.[cm]?jsx?$/.test(resolved.id)) {
                  targets.add(resolved.id);
                }
              },
              () => {},
            ),
          );
        }
      }
      await Promise.all(resolutions);
      const missing = [...targets].filter((id) => !this.source(id) && !attempted.has(id));
      if (missing.length === 0) {
        return;
      }
      for (const id of missing) {
        attempted.add(id);
      }
      await Promise.allSettled(missing.map((id) => this.#load(id, host, session, revision)));
    }
  }

  /**
   * Loads and scans one supported source unless it is already prepared.
   *
   * @param id - Full resolver ID.
   * @param host - Source loader and format metadata for this project.
   * @param session - Initialized session used to scan the source.
   * @param revision - Revision captured before loading. A newer revision discards this work.
   * @returns Completion of loading and scanning. Failed scans are not stored.
   * @throws If loading, projection, or native transport fails.
   */
  async #load(
    id: string,
    host: CompilerHost,
    session: NativeProjectSession,
    revision: number,
  ): Promise<void> {
    if (revision !== this.#revision || this.source(id) || sourceSupport(host, id) !== "source") {
      return;
    }
    const input = await loadSource(host, id);
    const source = "kind" in input ? input : await this.#prepareInput(input);
    if (revision !== this.#revision) {
      return;
    }
    const scan = session.scanSource(source);
    if (scan.kind !== "failed") {
      this.retain(source, scan.summary, revision);
    }
  }

  /**
   * Creates a source's checker inputs once, loading any required framework declarations.
   *
   * @param record - Retained source and scan results to update.
   * @returns Shared checker inputs. Later import updates also update this object.
   * @throws If the framework checker environment cannot be prepared.
   */
  #checkerSource(record: CapturedSource): TypeFactSource {
    return (record.checker ??= {
      ...record.source,
      ...checkerEnvironment(record.source),
      probes: record.summary.typeProbes,
      checkerSpans: record.summary.checkerSpans,
      checkerBindings: record.summary.checkerBindings,
      resolutions: record.resolutions,
    });
  }

  /**
   * Replaces import links and clears cached answers when a target or range changes.
   *
   * @param record - Retained source whose links are being replaced.
   * @param resolutions - Resolved targets with original UTF-8 byte ranges.
   */
  #setResolutions(record: CapturedSource, resolutions: CapturedSource["resolutions"]): void {
    if (
      record.resolutions.length === resolutions.length &&
      record.resolutions.every(
        (item, index) =>
          item.id === resolutions[index].id &&
          item.start === resolutions[index].start &&
          item.end === resolutions[index].end,
      )
    ) {
      return;
    }
    record.resolutions = resolutions;
    if (record.checker) {
      record.checker.resolutions = resolutions;
    }
    this.#changed();
  }

  /**
   * Clears import answers and marks checker inputs for installation on the next query.
   */
  #changed(): void {
    this.#resolutions = undefined;
    this.#generation++;
  }
}

/**
 * Normalizes a resolver ID for map lookups.
 *
 * @param id - Resolver ID, with either slash style for Windows paths.
 * @returns Forward slashes and, for absolute Windows paths, lowercase text.
 */
export function sourceKey(id: string): string {
  const normalized = id.replaceAll("\\", "/");
  return /^[a-z]:\//i.test(normalized) ? normalized.toLowerCase() : normalized;
}

/**
 * Compares supplied file contents without depending on map order.
 *
 * @param a - First map of filenames to text. Omission means no files.
 * @param b - Second map, interpreted in the same way.
 * @returns Whether both maps contain the same filenames and text.
 */
function sameFiles(a?: ReadonlyMap<string, string>, b?: ReadonlyMap<string, string>): boolean {
  return (
    (a?.size ?? 0) === (b?.size ?? 0) && [...(a ?? [])].every(([id, text]) => b?.get(id) === text)
  );
}

/**
 * Selects the part of a host resolution that analysis reads.
 *
 * @param host - Host whose `supports` and `typeFactsResolution` settings apply.
 * @param resolved - Host resolution, or null when unresolved.
 * @returns The resolved identity when it is loaded as source. Undefined for unresolved, external,
 * declaration, package, and other non-source targets, whose types the checker resolves itself.
 */
function analyzedTarget(
  host: CompilerHost,
  resolved: Awaited<ReturnType<CompilerHost["resolve"]>>,
): string | undefined {
  return resolved && !resolved.external && sourceSupport(host, resolved.id) === "source"
    ? resolved.id
    : undefined;
}
