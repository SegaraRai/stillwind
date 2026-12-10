import type {
  BaseConfig,
  LintSeverity,
  PreviewOptions,
  UtilitySortOptions,
} from "@stillwind/config";
import {
  fingerprint,
  type BindingEdit,
  type BindingReport,
  type NativeAssetRecord,
  type NativeDesignSystemLoader,
  type NativeEditorQuery,
  type NativeLintComment,
  type NativeModuleEditor,
  type NativeModuleSummary,
  type NativeProjectSession,
} from "@stillwind/native";
import type { PreparedSource } from "@stillwind/projection";

import { sourceKey } from "../compilation/project.ts";
import type { ModuleAnalysis } from "../compilation/request.ts";
import type { PluginRuntime } from "../css/plugins/runtime.ts";
import { pluginLoader } from "../css/plugins/session.ts";
import { CandidateQueries } from "./candidates.ts";
import type { PreviewSite } from "./previews.ts";
import { editorResult, type EditorEdit, type EditorRequest, type EditorResult } from "./request.ts";
import { sortSource } from "./sort.ts";
import { SourceIndex } from "./source/inputs.ts";
import { SourceQueries } from "./source/query.ts";

/**
 * Runs source editor requests and sorting diagnostics against captured compiler output.
 */
export class EditorSnapshot {
  /** Owned source buffers and projection metadata captured before publication. */
  readonly #sources: readonly PreparedSource[];

  /** First fix actions from compilation reports, captured in original coordinates. */
  readonly #fixes: readonly (readonly BindingEdit[])[];

  /** Checker ASTs, stable aliases, and captured emission plans for the graph's sources. */
  #index?: SourceIndex;
  /** Deferred inputs for constructing `#index` when all sources have no Stillwind syntax. */
  readonly #indexInit?: {
    inputs: Pick<ModuleAnalysis, "sources" | "dependencies">;
    session: NativeProjectSession;
    moduleIds: string[];
    cache: ConstructorParameters<typeof SourceIndex>[3];
  };
  /** True when cached scans prove none of the snapshot's sources use Stillwind macros or directives. */
  readonly #hasNoStillwind: boolean;

  /** Native design system and effective lint policy captured during construction. */
  readonly #query: NativeEditorQuery;

  /** Candidate caches shared by all queries against this snapshot. */
  readonly #candidates: CandidateQueries;

  /** Targets for explicit sorting and sorting fixes. False disables both. */
  readonly #sort: Readonly<UtilitySortOptions> | false;

  /** Effective prefer-sorted-utilities severity. Off skips its diagnostics and sorting in fixes. */
  readonly #sortSeverity: LintSeverity;

  /** Sorting reports cached by full compiler module identity, including empty results. */
  readonly #reports = new Map<string, BindingReport[]>();

  /** Optional shared sorting report cache across snapshots of one unchanged project revision. */
  readonly #sharedSortReports?: Map<string, BindingReport[]>;

  /** Completion, hover, and color queries, built lazily after preview CSS is rendered. */
  #queries?: SourceQueries;
  /** Deferred inputs for constructing `#queries` on first preview/hover/completion request. */
  readonly #queryInit: {
    config: BaseConfig & { preview?: PreviewOptions };
    catalog: readonly string[];
    plugins?: PluginRuntime;
  };

  /**
   * Captures recognized producers and compiler output for one set of source revisions.
   * Copies source metadata, dependencies, fix actions, and sorting settings before indexing them.
   * Building the source index also scans graph sources in the session.
   *
   * @param graph - Original sources, demanded dependencies, emitted CSS, and lint reports.
   * @param session - Session that compiled the graph and recognizes its producer identities.
   * @param loader - Completed design system with the same compiler options as the session.
   * @param config - Sorting targets and preview comments to capture. Effective lint policy comes
   * from the loader.
   * @param catalog - Finite plugin candidates offered without running their callbacks.
   * @param plugins - Runtime for resolving selected plugin completions without changing the session.
   * @throws If source transport, a projection map, or an original UTF-8 boundary is invalid.
   */
  constructor(
    graph: ModuleAnalysis,
    session: NativeProjectSession,
    loader: NativeDesignSystemLoader,
    config: BaseConfig & {
      preview?: PreviewOptions;
    },
    catalog: readonly string[] = [],
    plugins?: PluginRuntime,
    cache?: {
      previews: Map<
        string,
        {
          code: string;
          codeFingerprint: string;
          editor: NativeModuleEditor;
          revision: string;
          sites: readonly PreviewSite[];
          rendered: boolean;
        }
      >;
      scans: Map<
        string,
        {
          code: string;
          assets: Map<string, NativeAssetRecord>;
          lintComments: NativeLintComment[];
        }
      >;
      points: Map<string, { code: string; points: Map<number, number | null> }>;
      summary?: (source: PreparedSource) => NativeModuleSummary | undefined;
      projectGraph?: () => {
        sources: PreparedSource[];
        dependencies: { importer: string; specifier: string; id: string }[];
      };
      program?: {
        files: Map<string, { text: string; ast: import("typescript-6").SourceFile }>;
        checker: import("typescript-6").TypeChecker;
        mutated: Set<import("typescript-6").Symbol>;
      };
      indexed?: Map<
        string,
        {
          code: string;
          ast: import("typescript-6").SourceFile;
          literals: import("./source/literal.ts").UtilityLiteral[];
          containers: import("./source/inputs.ts").StyleInputContainer[];
        }
      >;
      query?: NativeEditorQuery;
      candidates?: CandidateQueries;
      sortReports?: Map<string, BindingReport[]>;
    },
  ) {
    const inputs = cache
      ? {
          sources: graph.sources,
          dependencies: graph.dependencies,
        }
      : structuredClone({
          sources: graph.sources,
          dependencies: graph.dependencies,
        });
    this.#sources = inputs.sources;
    this.#fixes = cache ? graph.fixes : structuredClone(graph.fixes);
    this.#hasNoStillwind =
      cache !== undefined &&
      inputs.sources.length > 0 &&
      inputs.sources.every((source) => {
        const summary = cache.summary?.(source);
        return (
          summary !== undefined &&
          summary.macroImports === 0 &&
          summary.assets.length === 0 &&
          summary.lintComments.length === 0
        );
      });
    const moduleIds = graph.modules.map((module) => module.moduleId);
    if (this.#hasNoStillwind) {
      this.#indexInit = { inputs, session, moduleIds, cache };
    } else {
      this.#index = new SourceIndex(inputs, session, moduleIds, cache);
    }
    // Plugin definitions added during compilation live in the session's latest loader.
    const activeLoader = pluginLoader(session) ?? loader;
    this.#query = cache ? (cache.query ??= activeLoader.editorQuery()) : activeLoader.editorQuery();
    this.#candidates = cache
      ? (cache.candidates ??= new CandidateQueries(this.#query))
      : new CandidateQueries(this.#query);
    this.#sharedSortReports = cache?.sortReports;
    const css = this.#query.lintSettings();
    this.#sort =
      config.sort === false
        ? false
        : {
            stringLiterals: config.sort?.stringLiterals ?? true,
            arrays: config.sort?.arrays ?? true,
          };
    this.#sortSeverity = (css["prefer-sorted-utilities"] as LintSeverity) ?? "off";
    this.#queryInit = { config, catalog, plugins };
  }

  /**
   * Loads plugin suggestions for a completion input, and callback-generated CSS for a selected
   * completion from this captured snapshot, so that a following {@link EditorSnapshot.query} can
   * use them. Other requests are ignored.
   *
   * @param id - Full resolver identity of the requested source.
   * @param request - Editor request. A `completion` request loads the plugin suggestions for the
   * candidate at its cursor. A `resolve` request for this snapshot's revision loads CSS, once for
   * each candidate.
   * @throws If a plugin fails or the native loader rejects the generated CSS.
   */
  async prepare(id: string, request: EditorRequest): Promise<void> {
    const source = this.#sources.find((source) => sourceKey(source.resolverId) === sourceKey(id));
    if (
      request.kind === "sort" ||
      request.kind === "fixes" ||
      request.kind === "definition" ||
      request.kind === "links"
    ) {
      return;
    }
    await this.#ensureQueries().prepare(source, request);
  }

  /**
   * Computes sorting diagnostics for all graph sources and caches them by module identity.
   * Effective lint severity and source suppression determine which reports are returned.
   * Compilation reports already present in the graph remain separate.
   *
   * @returns Independent copies of sorting reports for the captured sources.
   * @throws If candidate ranking fails or native report construction rejects a source URI or range.
   */
  reports(): BindingReport[] {
    for (const source of this.#sources) {
      this.#lint(source);
    }
    return structuredClone([...this.#reports.values()].flat());
  }

  /**
   * Queries a source by resolver identity. Unknown or unmapped positions produce no data.
   * Queries may populate caches, and returned edits leave the original document unchanged.
   *
   * @param id - Full resolver identity captured in the graph, including any query suffix.
   * @param request - Operation and positions in the original document's UTF-16 coordinate space.
   * Completion resolution must reuse the candidate, input boundary, and snapshot fingerprint.
   * @returns Data with the original source fingerprint, or undefined for an unknown source.
   * A known source with no applicable answer returns a result with the relevant field absent or empty.
   * @throws If native candidate resolution, CSS formatting, or lint suppression checks fail.
   */
  query(id: string, request: EditorRequest): EditorResult | undefined {
    const source = this.#sources.find((source) => sourceKey(source.resolverId) === sourceKey(id));
    if (!source) {
      return undefined;
    }

    const result: EditorResult = editorResult(source.document.code);
    if (request.kind === "definition") {
      return {
        ...result,
        definitions: [],
      };
    }
    if (request.kind === "links") {
      return {
        ...result,
        links: [],
      };
    }
    if (request.kind === "fixes" || request.kind === "sort") {
      const seed =
        request.kind === "fixes"
          ? uniqueEdits(
              this.#fixes
                .filter((edits) =>
                  edits.every(
                    (edit) =>
                      edit.location.uri === source.document.uri &&
                      edit.location.revision === result.revision,
                  ),
                )
                .flat()
                .map((edit) => ({
                  start: edit.location.startUtf16,
                  end: edit.location.endUtf16,
                  newText: edit.replacement,
                })),
            )
          : [];
      result.edits =
        !this.#hasNoStillwind && (request.kind === "sort" || this.#sortSeverity !== "off")
          ? sortSource(
              source,
              this.#ensureIndex(),
              this.#candidates,
              this.#sort,
              seed,
              request.kind === "sort"
                ? request.protectedRanges?.length
                  ? (start, end) =>
                      !request.protectedRanges!.some(
                        (range) => start < range.end && range.start < end,
                      )
                  : undefined
                : (start, end) =>
                    !this.#query.lintSuppressed(
                      source.document.code,
                      bytes(source.document.code, start),
                      bytes(source.document.code, end),
                      "prefer-sorted-utilities",
                      this.#ensureIndex().lintComments(source),
                    ),
            )
          : seed;
      return result;
    }
    return this.#ensureQueries().query(source, request, result);
  }

  /**
   * Ensures preview CSS is rendered and constructs `SourceQueries` on first non-sorting query.
   */
  #ensureIndex(): SourceIndex {
    if (!this.#index) {
      const { inputs, session, moduleIds, cache } = this.#indexInit!;
      this.#index = new SourceIndex(inputs, session, moduleIds, cache);
    }
    return this.#index;
  }

  #ensureQueries(): SourceQueries {
    if (!this.#queries) {
      const index = this.#ensureIndex();
      index.previews.ensureRendered();
      const { config, catalog, plugins } = this.#queryInit;
      const annotations = { ...config.preview };
      const revision = fingerprint(JSON.stringify([index.previews.revision, config]));
      this.#queries = new SourceQueries(
        index,
        this.#query,
        this.#candidates,
        revision,
        annotations,
        catalog,
        plugins,
      );
    }
    return this.#queries;
  }

  /**
   * Computes sorting edits once and records reports through the native lint policy.
   * UTF-16 edit boundaries are converted to original UTF-8 byte ranges before reporting.
   * Empty results are cached too, and a failed computation leaves the module uncached.
   *
   * @param source - Unchanged prepared source stored in this snapshot's graph.
   * @throws If candidate ranking fails or native reporting rejects the source URI or byte ranges.
   */
  #lint(source: PreparedSource): void {
    if (this.#reports.has(source.moduleId)) {
      return;
    }
    const cached = this.#sharedSortReports?.get(source.moduleId);
    if (cached) {
      this.#reports.set(source.moduleId, cached);
      return;
    }

    if (this.#hasNoStillwind || this.#sortSeverity === "off") {
      this.#reports.set(source.moduleId, []);
      this.#sharedSortReports?.set(source.moduleId, []);
      return;
    }
    const index = this.#ensureIndex();
    const edits = sortSource(source, index, this.#candidates, this.#sort);
    const reports = this.#query.reportSortEdits(
      source.document.uri,
      source.document.code,
      edits.map((edit) => ({
        start: bytes(source.document.code, edit.start),
        end: bytes(source.document.code, edit.end),
        replacement: edit.newText,
      })),
      index.lintComments(source),
    );
    this.#reports.set(source.moduleId, reports);
    this.#sharedSortReports?.set(source.moduleId, reports);
  }
}

/**
 * Converts an original document position to the native compiler's byte coordinates.
 *
 * @param text - Original source text whose encoding supplies the byte count.
 * @param offset - UTF-16 integer offset within `text`, at a Unicode scalar boundary.
 * The caller must ensure that the offset does not split a surrogate pair.
 * @returns Number of UTF-8 bytes before that position.
 */
function bytes(text: string, offset: number): number {
  return new TextEncoder().encode(text.slice(0, offset)).length;
}

/**
 * Sorts the supplied array in place and greedily keeps edits that do not overlap earlier ones.
 *
 * @param edits - Edits in the same original UTF-16 coordinate space. The array is reordered by
 * start and then end. Earlier starts win, and a shorter edit wins when starts are equal.
 * @returns A new array of accepted edit objects. Touching ranges and identical zero-width
 * insertions are retained. The edit objects themselves remain unchanged.
 */
function uniqueEdits(edits: EditorEdit[]): EditorEdit[] {
  const result: EditorEdit[] = [];
  for (const edit of edits.sort((a, b) => a.start - b.start || a.end - b.end)) {
    if (result.some((other) => other.start < edit.end && edit.start < other.end)) {
      continue;
    }
    result.push(edit);
  }
  return result;
}
