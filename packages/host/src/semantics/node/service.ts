import type { NativeAssetRecord, NativeTypeFact } from "@stillwind/native";
import type { Node, StringLiteral } from "tsrs/ast";
import {
  isCallExpression,
  isExportDeclaration,
  isImportDeclaration,
  isSourceFile,
  isStringLiteral,
} from "tsrs/ast/is";

import { startPhase, tracePhase } from "../../compilation/trace.ts";
import {
  TypeFactsError,
  type AvailableFacts,
  type TypeFactSource,
  type TypeFactsBackend,
  type UnverifiedRange,
} from "../backend.ts";
import { type CheckerSource, checkerId, withRequestedProbes } from "../checker-source.ts";
import { NodeChecker, type TypeScriptFactsStats } from "./checker.ts";
import { AssetTypeDecoder } from "./decoder.ts";
import { exportInterface } from "./export-interface.ts";
import { diagnosticText, producerArgumentDiagnostic, factsForSource } from "./facts.ts";
import {
  normalize,
  type CheckerSourceCache,
  type PreparedProject,
  type TypeFactsEnvironment,
  type TypeFactsInputs,
} from "./project.ts";

/**
 * Native declaration record carrying an identity, metadata, and the original-byte range of its
 * producer call.
 */
export type AssetRecord = NativeAssetRecord;

/** Semantic value attached to an original UTF-8 expression range for native lowering. */
export type TypeFact = NativeTypeFact;

/**
 * Collects declaration facts with a reusable Node checker. Close the service after pending queries finish.
 */
export class TypeScriptFactsService implements TypeFactsBackend {
  /** Project inputs retained until setProjectSources replaces them. Queries select a subset. */
  #installed?: {
    sources: readonly TypeFactSource[];
    assets: ReadonlyMap<string, readonly AssetRecord[]>;
    inputs: TypeFactsInputs;
  };

  /** Checker buffers prepared from the installed project inputs. */
  #prepared?: PreparedProject;

  /**
   * Producer types registered for one prepared project in one checker snapshot. Queries against
   * the same installed project reuse it until the snapshot or the preparation changes.
   */
  #decoder?: {
    snapshot: number;
    prepared: PreparedProject;
    decoder: AssetTypeDecoder;
    /** Checker filenames whose producers the decoder has registered. */
    registered: Set<string>;
    /** Import specifiers of files whose producers the decoder has seen, as authored. */
    seenImports: Set<string>;
    /** Mappings of `prepared` grouped by resolver identity. */
    bySource: Map<string, CheckerSource[]>;
  };

  /** Checker buffers of earlier preparations, reused while their inputs stay the same. */
  readonly #checkerSources: CheckerSourceCache = new WeakMap();

  /**
   * Whether close has been requested. Subsequent collections reject and repeated close calls do
   * nothing.
   */
  #closed = false;

  /** Checker process and snapshot caches owned by this service. */
  readonly #checker: NodeChecker;

  /** Paths observed by disk reads and existence checks, including missing paths and overlay checks. */
  readonly dependencies: Set<string>;

  /**
   * Live cumulative counters updated by this service. Consumers needing a stable report must copy
   * their values.
   */
  readonly stats: TypeScriptFactsStats;

  /**
   * Creates a service and starts its checker process without opening a snapshot.
   *
   * @param environment - Fixed project root and TypeScript settings.
   * @throws If the checker process cannot start.
   */
  constructor(environment: TypeFactsEnvironment) {
    this.#checker = new NodeChecker(environment);
    this.dependencies = this.#checker.dependencies;
    this.stats = this.#checker.stats;
  }

  /**
   * Keeps project inputs for later queries and clears prepared checker buffers.
   *
   * @param sources - Prepared project sources, retained by reference until replaced.
   * @param assets - Declarations grouped by compiler module ID, retained with the sources.
   * @param inputs - File overlays and ambient declarations. Omission supplies no extra files.
   * Do not mutate these inputs while they are installed. Queries select their own probes and sources.
   */
  setProjectSources(
    sources: readonly TypeFactSource[],
    assets: ReadonlyMap<string, readonly AssetRecord[]>,
    inputs: TypeFactsInputs = {},
  ): void {
    this.#installed = { sources, assets, inputs };
    this.#prepared = undefined;
  }

  /**
   * Collects finite declaration candidates for original-coordinate probes.
   *
   * Queries reuse the current snapshot when files have not changed. Mapping, assignment, and
   * identity errors throw TypeFactsError. Other checker failures restart the API and retry once.
   * Only diagnostics about Stillwind declaration contracts affect the result.
   *
   * @param sources - Prepared sources and original-byte probes, with validated projection
   * correspondences where needed.
   * @param assetsByModuleId - Declaration records keyed by compiler module identity.
   * @param inputs - Overlays and ambient declarations for an independent query. Omission supplies none.
   * When project sources are installed, preparation uses their installed inputs instead.
   * @returns Facts keyed by compiler module identity. Facts for the same original range are
   * deduplicated across buffers. Conflicting values throw. Known non-asset types produce null facts.
   * Unresolved recognition-only probes produce no fact.
   * @throws If the service is closed, preparation or checker contracts fail, or the API fails. A
   * failed query retry throws an AggregateError containing both query failures.
   */
  collect(
    sources: readonly TypeFactSource[],
    assetsByModuleId: ReadonlyMap<string, readonly AssetRecord[]>,
    inputs: TypeFactsInputs = {},
  ): Map<string, TypeFact[]> {
    return this.#collect(sources, assetsByModuleId, inputs, false).facts;
  }

  /**
   * Collects verified facts, reusing the snapshot when files have not changed.
   *
   * @param sources - Prepared sources and original UTF-8 probes with validated checker correspondences.
   * @param assetsByModuleId - Declaration records grouped by compiler module identity.
   * @param inputs - Overlays and ambient declarations for an independent query. Omission supplies none.
   * When project sources are installed, preparation uses their installed inputs instead.
   * @returns Verified facts and unavailable original ranges. Unavailable queries do not discard
   * facts collected for other expressions.
   * @throws If the service is closed, project preparation fails, facts conflict, or checker restart and retry fail.
   */
  collectAvailable(
    sources: readonly TypeFactSource[],
    assetsByModuleId: ReadonlyMap<string, readonly AssetRecord[]>,
    inputs: TypeFactsInputs = {},
  ): AvailableFacts {
    return this.#collect(sources, assetsByModuleId, inputs, true);
  }

  /**
   * Resolves authored imports and exports using module symbols in the selected TypeScript settings.
   *
   * @param sources - Prepared sources whose checker buffers contain the authored module requests.
   * Independent resolution ignores probes. An installed project also prepares its probes for later queries.
   * @param assetsByModuleId - Declaration records used to expose generated helper types.
   * @param inputs - Overlays and ambient declarations for independent resolution. Omission supplies none.
   * An installed project uses the inputs supplied by setProjectSources.
   * @returns Request-to-identity maps grouped by source resolver identity. Prepared checker paths
   * map back to resolver identities. Other resolutions retain checker filenames, including declarations.
   * Requests without a matching module symbol are omitted.
   * @throws If the service is closed, project preparation fails, or checker resolution fails.
   */
  resolveModules(
    sources: readonly TypeFactSource[],
    assetsByModuleId: ReadonlyMap<string, readonly AssetRecord[]>,
    inputs: TypeFactsInputs = {},
    onlySpecifiers?: ReadonlyMap<string, ReadonlySet<string>>,
  ): Map<string, Map<string, string>> {
    if (this.#closed) {
      throw new Error("TypeScript facts service is closed");
    }
    const inventory = this.#installed?.sources ?? sources;
    const prepared = this.#prepare(sources, assetsByModuleId, inputs, true);
    const project = this.#checker.updateProject(prepared);
    const byCheckerFile = new Map(
      inventory.map((source) => [normalize(checkerId(source)), source]),
    );
    const selected = new Set(sources.map((source) => source.resolverId));
    const result = new Map<string, Map<string, string>>();
    for (const mapping of prepared.mappings) {
      if (!selected.has(mapping.source.resolverId)) {
        continue;
      }
      const file = project.program.getSourceFile(mapping.id);
      if (!file) {
        continue;
      }
      const resolutions = result.get(mapping.source.resolverId) ?? new Map<string, string>();
      result.set(mapping.source.resolverId, resolutions);
      const specifiers: StringLiteral[] = [];
      for (const node of file.statements ?? []) {
        if (
          (isImportDeclaration(node) || isExportDeclaration(node)) &&
          node.moduleSpecifier &&
          isStringLiteral(node.moduleSpecifier)
        ) {
          specifiers.push(node.moduleSpecifier);
        }
      }
      const wanted = onlySpecifiers?.get(mapping.source.resolverId);
      for (const specifier of specifiers) {
        const key = `${specifier.getStart(file)}:${specifier.end}`;
        const authored = mapping.moduleSpecifiers.get(key) ?? specifier.text;
        if (wanted && !wanted.has(authored)) {
          continue;
        }
        const symbol = project.checker.getSymbolAtLocation(specifier);
        let resolvedNode: Node | undefined;
        for (const declaration of symbol?.declarations ?? []) {
          const resolved = declaration.resolve(project);
          if (
            resolved !== undefined &&
            (isSourceFile(resolved) || resolved.getSourceFile().isDeclarationFile)
          ) {
            resolvedNode = resolved;
            break;
          }
        }
        if (resolvedNode) {
          const fileName = resolvedNode.getSourceFile().fileName;
          const original = byCheckerFile.get(normalize(fileName));
          resolutions.set(authored, original?.resolverId ?? fileName);
        }
      }
    }
    return result;
  }

  /**
   * Describes the exports of an installed source as consumers read them through facts.
   *
   * @param resolverId - Resolver identity of a source passed to {@link setProjectSources}.
   * @returns A description that is equal in two installations when consumers read the same facts
   * from the exports. Returns undefined when the service is closed, no project is installed, the
   * source is not installed, the exports are too large to describe, or the checker fails.
   */
  exportInterface(resolverId: string): string | undefined {
    if (this.#closed || !this.#installed) {
      return undefined;
    }
    try {
      const { sources, assets, inputs } = this.#installed;
      const prepared = this.#prepare(sources, assets, inputs);
      const mappings = prepared.mappings.filter(
        (mapping) => mapping.source.resolverId === resolverId,
      );
      if (mappings.length === 0) {
        return undefined;
      }
      const project = tracePhase("checker-update", prepared.mappings.length, () =>
        this.#checker.updateProject(prepared),
      );
      const decoder = this.#producers(project, prepared, mappings);
      const parts: string[] = [];
      for (const mapping of mappings) {
        const file = project.program.getSourceFile(mapping.id);
        const description = file && exportInterface(project.checker, file, decoder);
        if (description === undefined) {
          return undefined;
        }
        parts.push(description);
      }
      return parts.join("\n\n");
    } catch {
      return undefined;
    }
  }

  /**
   * Prepares one request and retries an unexpected checker failure once with a clean API.
   *
   * @param sources - Prepared sources and original UTF-8 probes.
   * @param assetsByModuleId - Declaration records grouped by compiler identity.
   * @param inputs - Complete overlays and ambient declarations for the request.
   * @param available - Whether unavailable facts are recorded instead of rejecting the request.
   * @returns Collected facts and unavailable ranges from the successful attempt.
   * @throws If preparation fails, a TypeFactsError occurs, restart fails, or both query attempts fail.
   */
  #collect(
    sources: readonly TypeFactSource[],
    assetsByModuleId: ReadonlyMap<string, readonly AssetRecord[]>,
    inputs: TypeFactsInputs,
    available: boolean,
  ): AvailableFacts {
    if (this.#closed) {
      throw new Error("TypeScript facts service is closed");
    }
    let full: PreparedProject;
    if (this.#installed && !installedText(this.#installed.sources, sources)) {
      // A bundler can transform an entry before the compiler receives it. The installed project
      // keeps the file text, so this query prepares only its own sources.
      full = tracePhase("checker-prepare", sources.length, () =>
        this.#checker.prepareProject(sources, assetsByModuleId, inputs, this.#checkerSources),
      );
    } else {
      if (this.#installed) {
        const updated = withRequestedProbes(this.#installed.sources, sources);
        if (updated !== this.#installed.sources) {
          this.#installed = {
            ...this.#installed,
            sources: updated,
          };
          this.#prepared = undefined;
        }
      }
      full = this.#prepare(sources, assetsByModuleId, inputs);
    }
    const selected = new Set(sources.map((source) => source.resolverId));
    const mappings = full.mappings.filter((mapping) => selected.has(mapping.source.resolverId));
    try {
      return this.#collectPrepared(full, mappings, available);
    } catch (firstError) {
      if (firstError instanceof TypeFactsError) {
        throw firstError;
      }
      this.stats.restarts += 1;
      this.#restartApi();
      try {
        return this.#collectPrepared(full, mappings, available);
      } catch (retryError) {
        throw new AggregateError(
          [firstError, retryError],
          `tsrs checker failed before and after a clean restart: ${String(retryError)}`,
        );
      }
    }
  }

  /**
   * Reuses prepared project inputs or prepares only the requested sources if project preparation fails.
   *
   * @param sources - Requested sources to use when no project is installed or preparation fails.
   * @param assets - Declarations grouped by module ID for those sources.
   * @param inputs - Overlays and ambient declarations for the requested sources.
   * @param resolutionOnly - True omits probes when preparing only the requested sources for import resolution.
   * @returns Prepared checker files and mappings. Successful project preparation is cached.
   * @throws If the requested sources or their TypeScript configuration cannot be prepared.
   */
  #prepare(
    sources: readonly TypeFactSource[],
    assets: ReadonlyMap<string, readonly AssetRecord[]>,
    inputs: TypeFactsInputs,
    resolutionOnly = false,
  ): PreparedProject {
    if (this.#installed && this.#prepared) {
      return this.#prepared;
    }
    if (this.#installed) {
      try {
        const installed = this.#installed;
        this.#prepared = tracePhase("checker-prepare", installed.sources.length, () =>
          this.#checker.prepareProject(
            installed.sources,
            installed.assets,
            installed.inputs,
            this.#checkerSources,
          ),
        );
        return this.#prepared;
      } catch {
        // Unrelated invalid checker mappings must not reject a scoped query.
      }
    }
    return tracePhase("checker-prepare", sources.length, () =>
      this.#checker.prepareProject(
        resolutionOnly ? sources.map((source) => ({ ...source, probes: [] })) : sources,
        assets,
        inputs,
        this.#checkerSources,
      ),
    );
  }

  /**
   * Registers the producer types of the selected buffers and of every prepared buffer that they
   * import, directly or indirectly. Queries against the same preparation in the same checker
   * snapshot share the registrations, so each buffer is registered once per snapshot.
   *
   * Facts of a buffer can name declarations of any buffer that it imports, so the facts of a
   * buffer do not depend on the other buffers of a query.
   *
   * @param project - Checker project of the current snapshot.
   * @param prepared - Preparation that produced the snapshot's virtual files.
   * @param selected - Buffers whose facts the query reads.
   * @returns A decoder for the identities of `prepared`.
   */
  #producers(
    project: ReturnType<NodeChecker["updateProject"]>,
    prepared: PreparedProject,
    selected: readonly CheckerSource[],
  ): AssetTypeDecoder {
    if (this.#decoder?.snapshot !== this.stats.snapshots || this.#decoder.prepared !== prepared) {
      const bySource = new Map<string, CheckerSource[]>();
      for (const mapping of prepared.mappings) {
        const mappings = bySource.get(mapping.source.resolverId);
        if (mappings) {
          mappings.push(mapping);
        } else {
          bySource.set(mapping.source.resolverId, [mapping]);
        }
      }
      this.#decoder = {
        snapshot: this.stats.snapshots,
        prepared,
        decoder: new AssetTypeDecoder(
          project.checker,
          prepared.identities,
          this.#checker.properties,
        ),
        registered: new Set(),
        seenImports: new Set(),
        bySource,
      };
    }
    const { decoder, registered, seenImports, bySource } = this.#decoder;
    const pending = [...selected];
    const reached = new Set<string>();
    const unregistered: CheckerSource[] = [];
    while (pending.length > 0) {
      const mapping = pending.pop()!;
      if (reached.has(mapping.id)) {
        continue;
      }
      reached.add(mapping.id);
      if (!registered.has(mapping.id)) {
        unregistered.push(mapping);
      }
      for (const resolution of mapping.source.resolutions ?? []) {
        pending.push(...(bySource.get(resolution.id) ?? []));
      }
    }
    if (unregistered.length === 0) {
      return decoder;
    }
    // Registering a producer type inspects its declaring module, which reveals the brands of that
    // module. The first producer of a file that imports a new specifier usually reaches every macro
    // module, so the decoder registers the other producers only when decoding needs them.
    const end = startPhase("checker-producers");
    const eager: Node[] = [];
    const deferred: Node[] = [];
    for (const mapping of unregistered) {
      registered.add(mapping.id);
      if (mapping.producers.size === 0) {
        continue;
      }
      const file = project.program.getSourceFile(mapping.id);
      if (!file) {
        continue;
      }
      let importsNewSpecifier = false;
      for (const statement of file.statements ?? []) {
        if (
          isImportDeclaration(statement) &&
          statement.moduleSpecifier &&
          isStringLiteral(statement.moduleSpecifier) &&
          !seenImports.has(statement.moduleSpecifier.text)
        ) {
          seenImports.add(statement.moduleSpecifier.text);
          importsNewSpecifier = true;
        }
      }
      const [first, ...rest] = this.#checker
        .expressions(file)
        .filter(
          (node) =>
            isCallExpression(node) && mapping.producers.has(`${node.getStart(file)}:${node.end}`),
        );
      if (first && importsNewSpecifier) {
        eager.push(first);
        deferred.push(...rest);
      } else if (first) {
        deferred.push(first, ...rest);
      }
    }
    for (const type of this.#checker.types(project.checker, eager)) {
      if (type) {
        decoder.register(type);
      }
    }
    if (deferred.length > 0) {
      decoder.registerLazy(() =>
        this.#checker
          .types(project.checker, deferred)
          .filter((type): type is NonNullable<typeof type> => type !== undefined),
      );
    }
    end(eager.length);
    return decoder;
  }

  /**
   * Marks the service closed, disposes its retained snapshot, and closes the checker API. Repeated
   * calls return without further work.
   *
   * @throws If snapshot disposal or API cleanup fails.
   */
  close(): void {
    if (this.#closed) {
      return;
    }
    this.#closed = true;
    this.#prepared = undefined;
    this.#checker.close();
  }

  /**
   * Discards cached disk contents and the retained snapshot while keeping the selected environment.
   * The next collection opens a new project. Calls after close have no effect.
   *
   * @throws If checker cleanup or restart fails.
   */
  invalidate(): void {
    if (!this.#closed) {
      this.#restartApi();
    }
  }

  /**
   * Updates the snapshot and collects facts from the selected checker buffers.
   *
   * @param prepared - Virtual files, original-coordinate mappings, and serialized declaration identities.
   * @param selected - Mappings of `prepared` whose facts and diagnostics the query requests.
   * @param available - Whether contract failures become unverified ranges where recovery is possible.
   * @returns Deduplicated facts by compiler identity and unverified original UTF-8 ranges.
   * @throws If snapshot update fails, a checker file is missing, facts conflict, or strict collection fails.
   */
  #collectPrepared(
    prepared: PreparedProject,
    selected: readonly CheckerSource[],
    available: boolean,
  ): AvailableFacts {
    const project = tracePhase("checker-update", prepared.mappings.length, () =>
      this.#checker.updateProject(prepared),
    );
    const unverified: UnverifiedRange[] = [];
    const result = new Map<string, TypeFact[]>();
    const decoder = this.#producers(project, prepared, selected);
    const selectedSources: {
      mapping: CheckerSource;
      sourceFile: NonNullable<ReturnType<typeof project.program.getSourceFile>>;
      expressions: readonly Node[];
    }[] = [];
    const probes: Node[] = [];
    for (const mapping of selected) {
      const sourceFile = project.program.getSourceFile(mapping.id);
      if (!sourceFile) {
        throw new Error(`tsrs omitted ${mapping.id}`);
      }
      const expressions = this.#checker.expressions(sourceFile);
      selectedSources.push({ mapping, sourceFile, expressions });
      if (mapping.probes.size > 0) {
        for (const node of expressions) {
          if (mapping.probes.has(`${node.getStart(sourceFile)}:${node.end}`)) {
            probes.push(node);
          }
        }
      }
    }
    // One checker call for the probes of every selected file costs less than one call per file.
    // The checker keeps the types, so the per-file fact queries below read them without IPC.
    if (probes.length > 0 && selectedSources.length > 1) {
      tracePhase("checker-facts", selectedSources.length, () =>
        this.#checker.types(project.checker, probes),
      );
    }
    for (const { mapping, sourceFile, expressions } of selectedSources) {
      let diagnostics = this.#checker.diagnostics.get(mapping.id);
      if (!diagnostics) {
        diagnostics = tracePhase("checker-diagnostics", 1, () => [
          ...project.program.getSemanticDiagnostics(mapping.id),
        ]);
        this.#checker.diagnostics.set(mapping.id, diagnostics);
      }
      const diagnostic = diagnostics.find(
        (d) =>
          !producerArgumentDiagnostic(d, sourceFile, mapping) &&
          /stillwind\/v1:|StyleResult|StyleRef|StyleKeyframes|StyleViewTransition|StyleStoredVariant|__stillwindDeclarationIdentity|data-__stillwindStyleIdentity/.test(
            diagnosticText(d),
          ),
      );
      if (diagnostic) {
        const start = mapping.originalOffset(diagnostic.pos) ?? undefined;
        const end = mapping.originalOffset(diagnostic.end, true) ?? undefined;
        const message = diagnosticText(diagnostic).replace(
          /stillwind\/v1:[A-Za-z0-9_-]+/g,
          "declaration identity",
        );
        const error = new TypeFactsError(
          mapping.source.moduleId,
          start,
          end,
          "assignment",
          `TS${diagnostic.code}: ${message} Preserve declaration candidates with an explicit union or a generic parameter.`,
        );
        if (!available) {
          throw error;
        }
        unverified.push({ moduleId: error.moduleId, start, end, reason: error.message });
      }
      const facts = tracePhase("checker-facts", 1, () =>
        factsForSource(
          sourceFile,
          mapping,
          decoder,
          expressions,
          (nodes) => this.#checker.types(project.checker, nodes),
          available ? unverified : undefined,
        ),
      );
      const previous = result.get(mapping.source.moduleId) ?? [];
      for (const fact of facts) {
        const existing = previous.find(
          (value) => value.start === fact.start && value.end === fact.end,
        );
        if (existing && JSON.stringify(existing.value) !== JSON.stringify(fact.value)) {
          throw new TypeFactsError(
            mapping.source.moduleId,
            fact.start,
            fact.end,
            "checker",
            "Ambiguous checker results for this original expression",
          );
        }
        if (!existing) {
          previous.push(fact);
        }
      }
      result.set(mapping.source.moduleId, previous);
    }
    return {
      facts: result,
      unverified,
    };
  }

  /**
   * Clears prepared inputs and replaces the checker process after invalidation or query failure.
   */
  #restartApi(): void {
    this.#prepared = undefined;
    this.#decoder = undefined;
    this.#checker.restart();
  }
}

/**
 * Tests whether the installed project provides the text of every requested source.
 *
 * @param installed - Sources installed in the checker.
 * @param requested - Sources of one query.
 * @returns False when a requested source is missing or has different text.
 */
function installedText(
  installed: readonly TypeFactSource[],
  requested: readonly TypeFactSource[],
): boolean {
  const texts = new Map(installed.map((source) => [source.resolverId, source.document.code]));
  return requested.every((source) => texts.get(source.resolverId) === source.document.code);
}

/**
 * Collects facts with a temporary checker service and closes it afterward.
 *
 * @param sources - Prepared sources and their original-byte semantic probes.
 * @param assetsByModuleId - Native declarations keyed by compiler module identity.
 * @param environment - Fixed filesystem root and TypeScript settings for the temporary checker.
 * @param inputs - File replacements and declarations required by this collection.
 * @returns Facts keyed by compiler module identity. The temporary checker is closed before returning.
 * @throws If service startup, fact collection, or cleanup fails.
 */
export function collectTypeScriptFacts(
  sources: readonly TypeFactSource[],
  assetsByModuleId: ReadonlyMap<string, readonly AssetRecord[]>,
  environment: TypeFactsEnvironment,
  inputs: TypeFactsInputs = {},
): Map<string, TypeFact[]> {
  const service = new TypeScriptFactsService(environment);
  try {
    return service.collect(sources, assetsByModuleId, inputs);
  } finally {
    service.close();
  }
}
