import type { Expression, ImportDeclaration, ModuleExportName, Node } from "@oxc-project/types";
import type {
  NativeAssetRecord,
  NativeLintComment,
  NativeModuleSummary,
  NativeProjectSession,
} from "@stillwind/native";
import type { PreparedSource, ScriptSyntax } from "@stillwind/projection";

import type { PreparedGraph } from "../../compilation/project.ts";
import type { ModuleAnalysis } from "../../compilation/request.ts";
import { projectionPoints } from "../../semantics/checker-source.ts";
import { isPropertyAccess, isWrapper, parseSyntax, walk, type SyntaxTree } from "./syntax.ts";

/** Parsed checker buffers of a fixed source graph, with the import links between them. */
export interface BindingsProgram {
  /** Parsed buffers keyed by checker filename, with the text each was parsed from. */
  files: Map<string, BindingsFile>;
}

/** One parsed checker buffer of a {@link BindingsProgram}. */
interface BindingsFile {
  /** Checker text that `tree` was parsed from. */
  text: string;
  /** Parsed text, parent links, and symbols. */
  tree: SyntaxTree;
  /** Prepared source whose resolver identity selects the import links of this file. */
  source: PreparedSource;
  /** Checker filenames of resolved imports, keyed by module specifier. */
  imports: Map<string, string>;
}

/** A symbol of one file in a {@link BindingsProgram}. */
interface BoundSymbol {
  /** Checker filename of the declaring file. */
  file: string;
  /** Index into the symbol table of that file's tree. */
  index: number;
}

/** One parsed syntax tree cached with the checker text and dialect it was parsed from. */
export interface CachedSyntaxTree {
  /** Checker text that `tree` was parsed from. */
  text: string;
  /** Dialect language of the buffer. */
  language: ScriptSyntax["language"];
  /** Module grammar of the buffer. */
  moduleKind: ScriptSyntax["moduleKind"];
  /** Immutable parsed tree. */
  tree: SyntaxTree;
}

/**
 * Scan results and parsed buffers that editor snapshots of one unchanged project revision
 * share. Maps are keyed by full compiler module identity, and each entry records the text it
 * was built from, so a changed text builds the entry again.
 */
export interface BindingsCache {
  /** Asset ranges and `swlint-*` comments of each source, with its original buffer. */
  scans: Map<
    string,
    { code: string; assets: Map<string, NativeAssetRecord>; lintComments: NativeLintComment[] }
  >;
  /** Projection points of each source, with its checker text. */
  points: Map<string, ProjectionPoints>;
  /** Returns the scan summary that the project keeps for a source, or undefined. */
  summary?: (source: PreparedSource) => NativeModuleSummary | undefined;
  /** Returns the project's prepared sources and import links for building `program`. */
  projectGraph?: () => PreparedGraph;
  /**
   * Parsed buffers of the whole project graph. A binder uses them only when every one of its
   * source texts matches, so that snapshots do not parse unchanged sources again.
   */
  program?: BindingsProgram;
  /**
   * Parsed syntax trees keyed by checker filename. Retained across revisions so unchanged files
   * are not reparsed when another file is edited.
   */
  syntaxTrees?: Map<string, CachedSyntaxTree>;
}

/** Projection points of one source, with the checker text that they were collected from. */
export interface ProjectionPoints {
  /** Checker text of the source. */
  code: string;
  /** Generated UTF-16 positions mapped to original positions. Null marks conflicting origins. */
  points: Map<number, number | null>;
  /** Anchor index over `points`, built on the first range lookup that needs an anchor. */
  anchors?: ProjectionAnchors;
}

/**
 * Projection points with an unambiguous origin, ordered by generated position, with the extent
 * over which each point's generated text equals the original text.
 */
interface ProjectionAnchors {
  /** Generated text that the extents were measured against. */
  generated: string;
  /** Original text that the extents were measured against. */
  original: string;
  /** Generated UTF-16 positions in ascending order. */
  positions: Int32Array;
  /** Original UTF-16 position of each entry in `positions`. */
  originals: Int32Array;
  /**
   * Exclusive generated end of the text that matches the original text from each anchor.
   * A node that starts after an anchor maps through it only when the node ends at or before this end.
   */
  reach: Float64Array;
  /** Largest `reach` value among the anchor at each index and all anchors before it. */
  reachMax: Float64Array;
}

/**
 * Resolves declaration identities and original ranges in a fixed source graph.
 */
export class SourceBindings {
  /** In-memory files keyed by checker filename with slash separators and preserved casing. */
  readonly files = new Map<
    string,
    {
      /** Prepared source that owns this tree and its projection correspondences. */
      source: PreparedSource;
      /** Tree parsed from direct source text or the prepared projection. */
      tree: SyntaxTree;
    }
  >();

  /** Producers keyed first by module identity, then by `start:end` in original UTF-16 coordinates. */
  readonly #assets = new Map<string, Map<string, NativeAssetRecord>>();

  /** Comments with `swlint-*` directives keyed by module identity, from each source's scan. */
  readonly #lintComments = new Map<string, NativeLintComment[]>();

  /** Resolved producers and cached misses for nodes in the captured trees. */
  readonly #nodeAssets = new WeakMap<Node, NativeAssetRecord | undefined>();

  /** Projection points of each source, keyed by module identity. */
  readonly #points = new Map<string, ProjectionPoints>();

  /** Parsed files and import links of the graph, or of the project graph that contains it. */
  readonly #program: BindingsProgram;

  /**
   * Parses sources, scans declaration records, and links imports without reading disk.
   *
   * @param graph - Fixed sources and resolved dependencies from one analysis. Do not mutate its sources.
   * @param session - Session used to scan those sources. Capture previews before constructing this binder.
   * @param cache - Scan results and parsed program shared with other binders of the same project
   * revision. A source whose scan the cache or the project keeps is not scanned again.
   * @throws If source scanning or projection mapping fails.
   */
  constructor(
    graph: Pick<ModuleAnalysis, "sources" | "dependencies">,
    session: NativeProjectSession,
    cache?: BindingsCache,
  ) {
    for (const source of graph.sources) {
      const text = checkerText(source);
      const cachedPoints = cache?.points.get(source.moduleId);
      if (cachedPoints && cachedPoints.code === text) {
        this.#points.set(source.moduleId, cachedPoints);
      } else {
        const entry: ProjectionPoints = { code: text, points: projectionPoints(source) };
        this.#points.set(source.moduleId, entry);
        cache?.points.set(source.moduleId, entry);
      }
      const cachedScan = cache?.scans.get(source.moduleId);
      if (cachedScan && cachedScan.code === source.document.code) {
        this.#assets.set(source.moduleId, cachedScan.assets);
        this.#lintComments.set(source.moduleId, cachedScan.lintComments);
      } else {
        const retained = cache?.summary?.(source);
        const summary =
          retained ??
          (() => {
            const scan = session.scanSource(source);
            return scan.kind === "ready" ? scan.summary : undefined;
          })();
        const assets = assetRanges(source.document.code, summary ? summary.assets : []);
        const lintComments = summary ? summary.lintComments : [];
        this.#assets.set(source.moduleId, assets);
        this.#lintComments.set(source.moduleId, lintComments);
        cache?.scans.set(source.moduleId, { code: source.document.code, assets, lintComments });
      }
    }

    if (cache?.projectGraph && !cache.program) {
      const full = cache.projectGraph();
      if (full.sources.length > 0) {
        cache.program = buildBindingsProgram(full.sources, full.dependencies, cache.syntaxTrees);
        if (cache.syntaxTrees) {
          for (const key of cache.syntaxTrees.keys()) {
            if (!cache.program.files.has(key)) {
              cache.syntaxTrees.delete(key);
            }
          }
        }
      }
    }

    const shared = cache?.program;
    const canReuseShared =
      shared !== undefined &&
      graph.sources.every(
        (source) =>
          shared.files.get(checkerName(source.checkerFileName))?.text === checkerText(source),
      );
    this.#program = canReuseShared
      ? shared
      : buildBindingsProgram(graph.sources, graph.dependencies, cache?.syntaxTrees);
    for (const source of graph.sources) {
      const fileName = checkerName(source.checkerFileName);
      this.files.set(fileName, {
        source,
        tree: this.#program.files.get(fileName)!.tree,
      });
    }
  }

  /**
   * Recognizes a direct method of an imported Stillwind style producer.
   * Other property accesses with the same spelling do not establish producer authority.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Expression in one of this index's trees.
   * @param name - Exact method spelling, such as `keyframes` or `viewTransition`.
   * @returns Whether the receiver is a supported value import of `style` and the method matches.
   */
  producer(source: PreparedSource, node: Node, name: string): boolean {
    return isPropertyAccess(node, name) && this.styleImport(source, node.object);
  }

  /**
   * Checks direct named imports of `style` and namespace accesses to that export.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Expression in this index's trees. Supported imports come from
   * Stillwind's framework and vanilla entrypoints.
   * @returns Whether a value import establishes that producer. Type-only imports and symbols
   * that are assigned anywhere in their file fail this check.
   */
  styleImport(source: PreparedSource, node: Node): boolean {
    const namespace = isPropertyAccess(node, "style");
    const reference = namespace ? node.object : node;
    if (reference.type !== "Identifier") {
      return false;
    }
    const file = checkerName(source.checkerFileName);
    const symbol = this.#symbolAt(file, reference);
    if (!symbol || this.#mutated(symbol)) {
      return false;
    }
    const specifier = this.#declaration(symbol)?.parent;
    if (
      !specifier ||
      (namespace
        ? specifier.type !== "ImportNamespaceSpecifier"
        : specifier.type !== "ImportSpecifier" ||
          exportName(specifier.imported) !== "style" ||
          specifier.importKind === "type")
    ) {
      return false;
    }
    const owner = specifier.parent;
    return (
      owner?.type === "ImportDeclaration" &&
      owner.importKind !== "type" &&
      /^stillwind\/(?:alpine|astro|lit|preact|qwik|react|solid|svelte|vanilla|vue)$/.test(
        owner.source.value,
      )
    );
  }

  /**
   * Maps a tree node to an exact range in its original document.
   * For projections, an anchor is accepted only when the intervening and selected text match
   * the original buffer. A conflicting mapping at the node's start prevents fallback to an anchor.
   * A range that a repaired parse extended ends at the end of the parsed buffer text.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Node or token range from this index, without leading trivia.
   * @returns Inclusive start and exclusive end in original UTF-16 coordinates, or undefined
   * when a projection cannot map the text exactly.
   */
  range(
    source: PreparedSource,
    node: { readonly start: number; readonly end: number },
  ): [number, number] | undefined {
    const tree = this.files.get(checkerName(source.checkerFileName))?.tree;
    if (!tree) {
      return undefined;
    }
    const start = node.start;
    const end = Math.min(node.end, tree.limit);
    if (start > end) {
      return undefined;
    }
    if (source.kind === "direct") {
      return [start, end];
    }
    const entry = this.#points.get(source.moduleId)!;
    const exact = entry.points.get(start);
    if (exact !== undefined) {
      if (exact === null) {
        return undefined;
      }
      return source.document.code.slice(exact, exact + end - start) === tree.text.slice(start, end)
        ? [exact, exact + end - start]
        : undefined;
    }
    if (entry.anchors?.original !== source.document.code || entry.anchors.generated !== tree.text) {
      entry.anchors = projectionAnchors(entry.points, tree.text, source.document.code);
    }
    const { positions, originals, reach, reachMax } = entry.anchors;
    // Selects the last anchor at or before `start`.
    let low = 0;
    let high = positions.length;
    while (low < high) {
      const middle = (low + high) >>> 1;
      if (positions[middle]! <= start) {
        low = middle + 1;
      } else {
        high = middle;
      }
    }
    if (low === 0 || reachMax[low - 1]! < end) {
      return undefined;
    }
    for (let index = low - 1; index >= 0; index--) {
      if (reach[index]! >= end) {
        const offset = originals[index]! + start - positions[index]!;
        return [offset, offset + end - start];
      }
    }
    return undefined;
  }

  /**
   * Resolves a native producer or an alias through stable variable initializers and imports.
   * Both successful resolutions and misses are cached for the node.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Node from this index. Alias chains may reach another source in the same graph.
   * @returns A shared native record that callers must keep unchanged, or undefined when no
   * producer is found. Mutated bindings and cyclic aliases stop alias resolution.
   */
  asset(source: PreparedSource, node: Node): NativeAssetRecord | undefined {
    if (!this.#nodeAssets.has(node)) {
      this.#nodeAssets.set(node, this.#resolveAsset(source, node, new Set()));
    }
    return this.#nodeAssets.get(node);
  }

  /**
   * Follows a stable identifier or namespace-import reference to its final initializer
   * expression across the captured source graph. Mutated bindings and cyclic aliases stop
   * resolution.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Reference expression to resolve.
   * @returns The declaring source and initializer expression, or undefined when `node` does
   * not reference a stable variable initializer.
   */
  initializer(
    source: PreparedSource,
    node: Node,
  ): { source: PreparedSource; node: Expression } | undefined {
    const seen = new Set<string>();
    let resolved: { source: PreparedSource; node: Expression } | undefined;
    for (;;) {
      const next = this.#follow(source, node, seen);
      if (!next) {
        return resolved;
      }
      resolved = next;
      source = next.source;
      node = next.node;
    }
  }

  /**
   * Returns the comments that contain `swlint-*` directives in `source`'s original buffer.
   *
   * @param source - Prepared source of this index.
   * @returns Comment bodies in original UTF-8 byte offsets, or an empty list when the scan
   * failed. Callers must keep the returned list unchanged.
   */
  lintComments(source: PreparedSource): NativeLintComment[] {
    return this.#lintComments.get(source.moduleId) ?? [];
  }

  /**
   * Follows a producer range or a stable alias chain without caching intermediate nodes.
   * Exact native producer records take precedence over checks on alias bindings.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Expression to resolve, including supported TypeScript wrappers.
   * @param seen - Symbols already visited in the current chain. Visited symbols are added
   * even when resolution fails, so a separate chain needs a fresh set.
   * @returns The native record reached by the chain, or undefined for mutated, cyclic,
   * missing, or unsupported bindings.
   */
  #resolveAsset(
    source: PreparedSource,
    node: Node,
    seen: Set<string>,
  ): NativeAssetRecord | undefined {
    const range = this.range(source, node);
    if (range) {
      const found = this.#assets.get(source.moduleId)?.get(`${range[0]}:${range[1]}`);
      if (found) {
        return found;
      }
    }
    if (isWrapper(node)) {
      return this.#resolveAsset(source, node.expression, seen);
    }
    const next = this.#follow(source, node, seen);
    return next ? this.#resolveAsset(next.source, next.node, seen) : undefined;
  }

  /**
   * Follows one stable reference, after removing wrappers, to the initializer of the variable
   * that it names. An imported name is followed through the export chain of its module.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Identifier or namespace member access, possibly wrapped.
   * @param seen - Symbols already visited in the current chain. Visited symbols are added.
   * @returns The declaring source and initializer, or undefined when the reference is not a
   * stable variable with an initializer, or when the chain revisits a symbol.
   */
  #follow(
    source: PreparedSource,
    node: Node,
    seen: Set<string>,
  ): { source: PreparedSource; node: Expression } | undefined {
    while (isWrapper(node)) {
      node = node.expression;
    }
    const file = checkerName(source.checkerFileName);
    let symbol: BoundSymbol | undefined;
    if (isPropertyAccess(node) && node.object.type === "Identifier") {
      const receiver = this.#symbolAt(file, node.object);
      const specifier = receiver && this.#declaration(receiver)?.parent;
      if (specifier?.type !== "ImportNamespaceSpecifier") {
        return undefined;
      }
      const target = this.#program.files
        .get(file)
        ?.imports.get((specifier.parent as ImportDeclaration).source.value);
      symbol = target ? this.#exported(target, node.property.name, new Set()) : undefined;
    } else if (node.type === "Identifier") {
      symbol = this.#symbolAt(file, node);
    }
    if (!symbol || this.#mutated(symbol) || seen.has(symbolKey(symbol))) {
      return undefined;
    }
    seen.add(symbolKey(symbol));
    const aliased = this.#aliased(symbol);
    if (aliased !== symbol) {
      if (!aliased || this.#mutated(aliased) || seen.has(symbolKey(aliased))) {
        return undefined;
      }
      seen.add(symbolKey(aliased));
      symbol = aliased;
    }
    const declarator = this.#declaration(symbol)?.parent;
    if (
      declarator?.type !== "VariableDeclarator" ||
      declarator.id !== this.#declaration(symbol) ||
      !declarator.init
    ) {
      return undefined;
    }
    const owner = this.files.get(symbol.file)?.source;
    return owner ? { source: owner, node: declarator.init } : undefined;
  }

  /**
   * Finds the symbol that an identifier references or declares.
   *
   * @param file - Checker filename of the identifier's tree.
   * @param node - Identifier.
   * @returns The symbol, or undefined for an unresolved name.
   */
  #symbolAt(file: string, node: Node): BoundSymbol | undefined {
    const index = this.#program.files.get(file)?.tree.symbols.get(node.start);
    return index === undefined ? undefined : { file, index };
  }

  /**
   * Returns the identifier that declares a symbol.
   *
   * @param symbol - Symbol of this index's program.
   * @returns The declaring identifier, whose parent identifies the declaration kind.
   */
  #declaration(symbol: BoundSymbol): Node | undefined {
    return this.#program.files.get(symbol.file)?.tree.declarations[symbol.index];
  }

  /**
   * Reports whether a write reference in the declaring file targets a symbol.
   *
   * @param symbol - Symbol of this index's program.
   * @returns Whether the symbol is assigned, updated, or otherwise written.
   */
  #mutated(symbol: BoundSymbol): boolean {
    return this.#program.files.get(symbol.file)?.tree.mutated[symbol.index] ?? false;
  }

  /**
   * Resolves an imported name to the symbol that its module chain finally exports.
   *
   * @param symbol - Symbol to resolve.
   * @param seen - Visited `file:name` export pairs for cycle detection.
   * @returns `symbol` itself when it is not a named or default import, the exported symbol, or
   * undefined when the import has no linked module, is cyclic, or has no matching export.
   */
  #aliased(symbol: BoundSymbol, seen: Set<string> = new Set()): BoundSymbol | undefined {
    const specifier = this.#declaration(symbol)?.parent;
    if (specifier?.type !== "ImportSpecifier" && specifier?.type !== "ImportDefaultSpecifier") {
      return symbol;
    }
    const declaration = specifier.parent as ImportDeclaration;
    const target = this.#program.files.get(symbol.file)?.imports.get(declaration.source.value);
    if (!target) {
      return undefined;
    }
    return this.#exported(
      target,
      specifier.type === "ImportSpecifier" ? exportName(specifier.imported) : "default",
      seen,
    );
  }

  /**
   * Finds the local symbol that a module exports under a name, through re-exports and
   * imported bindings.
   *
   * @param file - Checker filename of the module.
   * @param name - Export name, or `default`.
   * @param seen - Visited `file:name` pairs. Visited pairs are added.
   * @returns The final local symbol, or undefined for a missing, namespace, or cyclic export.
   */
  #exported(file: string, name: string, seen: Set<string>): BoundSymbol | undefined {
    const entry = this.#program.files.get(file);
    if (!entry || seen.has(`${file}:${name}`)) {
      return undefined;
    }
    seen.add(`${file}:${name}`);
    /**
     * Resolves a local binding that a module exports, following it when it is an import.
     *
     * @param node - Identifier that names the binding.
     * @returns The final symbol, or undefined when it cannot be resolved.
     */
    const local = (node: Node): BoundSymbol | undefined => {
      const symbol = this.#symbolAt(file, node);
      return symbol && this.#aliased(symbol, seen);
    };
    const stars: string[] = [];
    for (const statement of entry.tree.program.body) {
      if (statement.type === "ExportNamedDeclaration") {
        const declaration = statement.declaration;
        if (declaration?.type === "VariableDeclaration") {
          for (const declarator of declaration.declarations) {
            if (declarator.id.type === "Identifier" && declarator.id.name === name) {
              return this.#symbolAt(file, declarator.id);
            }
          }
        } else if (
          (declaration?.type === "FunctionDeclaration" ||
            declaration?.type === "ClassDeclaration") &&
          declaration.id?.name === name
        ) {
          return this.#symbolAt(file, declaration.id);
        }
        for (const specifier of statement.specifiers) {
          if (exportName(specifier.exported) !== name) {
            continue;
          }
          if (statement.source) {
            const target = entry.imports.get(statement.source.value);
            return target ? this.#exported(target, exportName(specifier.local), seen) : undefined;
          }
          return local(specifier.local);
        }
      } else if (statement.type === "ExportDefaultDeclaration" && name === "default") {
        const declaration = statement.declaration;
        if (declaration.type === "Identifier") {
          return local(declaration);
        }
        return (declaration.type === "FunctionDeclaration" ||
          declaration.type === "ClassDeclaration") &&
          declaration.id
          ? this.#symbolAt(file, declaration.id)
          : undefined;
      } else if (statement.type === "ExportAllDeclaration") {
        if (statement.exported) {
          if (exportName(statement.exported) === name) {
            return undefined;
          }
        } else if (name !== "default") {
          stars.push(statement.source.value);
        }
      }
    }
    for (const specifier of stars) {
      const target = entry.imports.get(specifier);
      const found = target && this.#exported(target, name, seen);
      if (found) {
        return found;
      }
    }
    return undefined;
  }

  /**
   * Finds the smallest mapped node that contains an original document position.
   *
   * @param source - Prepared source whose checker filename selects a file in this index.
   * @param offset - Original UTF-16 cursor offset. Containment uses half-open ranges.
   * @returns The containing node, or undefined when the file is absent or no mapped node
   * contains the position. A position at a node's exclusive end does not select that node.
   * The text of a template without substitutions selects the template itself.
   */
  nodeAt(source: PreparedSource, offset: number): Node | undefined {
    const file = this.files.get(checkerName(source.checkerFileName));
    let best: Node | undefined;
    if (file) {
      walk(file.tree, (node) => {
        if (
          node.type === "TemplateElement" &&
          node.parent?.type === "TemplateLiteral" &&
          node.parent.expressions.length === 0
        ) {
          return;
        }
        const range = this.range(source, node);
        if (
          range &&
          range[0] <= offset &&
          offset < range[1] &&
          (!best || node.end - node.start < best.end - best.start)
        ) {
          best = node;
        }
      });
    }
    return best;
  }
}

/**
 * Converts native producer call ranges with one traversal of the original source.
 *
 * @param text - Original document text that owns every producer range.
 * @param assets - Native records whose call ranges use original UTF-8 byte offsets.
 * @returns Records keyed by `start:end`, where both offsets use original UTF-16 coordinates.
 * @throws If a call boundary falls inside a UTF-8 sequence or outside the source.
 */
function assetRanges(
  text: string,
  assets: readonly NativeAssetRecord[],
): Map<string, NativeAssetRecord> {
  const offsets = [...new Set(assets.flatMap((asset) => [asset.callStart, asset.callEnd]))].sort(
    (a, b) => a - b,
  );
  const positions = new Map<number, number>();
  let byte = 0;
  let utf16 = 0;
  for (const offset of offsets) {
    while (byte < offset && utf16 < text.length) {
      const point = text.codePointAt(utf16)!;
      byte += point <= 0x7f ? 1 : point <= 0x7ff ? 2 : point <= 0xffff ? 3 : 4;
      utf16 += point > 0xffff ? 2 : 1;
    }
    if (byte !== offset) {
      throw new Error("Invalid original UTF-8 boundary");
    }
    positions.set(offset, utf16);
  }
  return new Map(
    assets.map((asset) => [
      `${positions.get(asset.callStart)}:${positions.get(asset.callEnd)}`,
      asset,
    ]),
  );
}

/**
 * Provides the separator spelling used by the in-memory checker file map.
 *
 * @param name - Checker filename with either slash or backslash separators.
 * @returns The filename with slash separators. Casing and path segments remain unchanged.
 */
function checkerName(name: string): string {
  return name.replaceAll("\\", "/");
}

/**
 * Orders the unambiguous projection points and measures how far each one maps text exactly.
 *
 * @param points - Generated UTF-16 positions mapped to original positions or to null.
 * @param generated - Checker text that the generated positions index.
 * @param original - Document text that the original positions index.
 * @returns Anchors that answer each range lookup with a binary search instead of text slices
 * whose total length grows with the number of points.
 */
function projectionAnchors(
  points: Map<number, number | null>,
  generated: string,
  original: string,
): ProjectionAnchors {
  const entries = [...points]
    .filter((entry): entry is [number, number] => entry[1] !== null)
    .sort((a, b) => a[0] - b[0]);
  const positions = Int32Array.from(entries, (entry) => entry[0]);
  const originals = Int32Array.from(entries, (entry) => entry[1]);
  const reach = new Float64Array(entries.length);
  const reachMax = new Float64Array(entries.length);
  for (let index = entries.length - 1; index >= 0; index--) {
    const position = positions[index]!;
    const origin = originals[index]!;
    let length = 0;
    const next = index + 1 < entries.length ? index + 1 : -1;
    // Adjacent anchors with the same displacement share their matching text, so the extent of
    // the next anchor continues this one when the text between them also matches.
    const gap = next < 0 ? 0 : positions[next]! - position;
    const shared = next >= 0 && originals[next]! - origin === gap;
    const limit = shared ? gap : Infinity;
    while (
      length < limit &&
      position + length < generated.length &&
      origin + length < original.length &&
      generated.charCodeAt(position + length) === original.charCodeAt(origin + length)
    ) {
      length++;
    }
    reach[index] = shared && length === gap ? reach[next]! : position + length;
  }
  for (let index = 0; index < entries.length; index++) {
    reachMax[index] = Math.max(reach[index]!, index > 0 ? reachMax[index - 1]! : -Infinity);
  }
  return { generated, original, positions, originals, reach, reachMax };
}

/**
 * Parses the checker buffers of a fixed graph and links their imports.
 *
 * @param sources - Prepared sources. Trees use projected text when present.
 * @param dependencies - Import links. The first link for an importer and specifier wins, and links
 * without an identity or to a source outside `sources` resolve to nothing.
 * @returns The parsed files of `sources`, keyed by checker filename.
 */
function buildBindingsProgram(
  sources: readonly PreparedSource[],
  dependencies: readonly {
    importer: string;
    specifier: string;
    id?: string | undefined;
  }[],
  syntaxTrees?: Map<string, CachedSyntaxTree>,
): BindingsProgram {
  const byResolverId = new Map<string, string>();
  for (const source of sources) {
    byResolverId.set(source.resolverId, checkerName(source.checkerFileName));
  }
  const links = new Map<string, Map<string, string>>();
  for (const dependency of dependencies) {
    const target = dependency.id ? byResolverId.get(dependency.id) : undefined;
    let bySpecifier = links.get(dependency.importer);
    if (!bySpecifier) {
      bySpecifier = new Map();
      links.set(dependency.importer, bySpecifier);
    }
    if (!bySpecifier.has(dependency.specifier) && dependency.id) {
      bySpecifier.set(dependency.specifier, target ?? "");
    }
  }
  const files = new Map<string, BindingsFile>();
  for (const source of sources) {
    const fileName = checkerName(source.checkerFileName);
    const text = checkerText(source);
    const syntax = source.kind === "direct" ? source.syntax : source.projection.syntax;
    const cached = syntaxTrees?.get(fileName);
    let tree: SyntaxTree;
    if (
      cached &&
      cached.text === text &&
      cached.language === syntax.language &&
      cached.moduleKind === syntax.moduleKind
    ) {
      tree = cached.tree;
    } else {
      tree = parseSyntax(text, syntax);
      syntaxTrees?.set(fileName, {
        text,
        language: syntax.language,
        moduleKind: syntax.moduleKind,
        tree,
      });
    }
    const imports = new Map(
      [...(links.get(source.resolverId) ?? [])].filter(([, target]) => target !== ""),
    );
    files.set(fileName, {
      text,
      tree,
      source,
      imports,
    });
  }
  return { files };
}

/**
 * Selects the text that the editor parses for a source.
 *
 * @param source - Prepared source.
 * @returns The original text of a direct source, or the projected text.
 */
function checkerText(source: PreparedSource): string {
  return source.kind === "direct" ? source.document.code : source.projection.code;
}

/**
 * Returns the name of a module export or import specifier.
 *
 * @param node - Identifier or string literal of the specifier.
 * @returns The identifier name or the string value.
 */
function exportName(node: ModuleExportName): string {
  return node.type === "Identifier" ? node.name : node.value;
}

/**
 * Returns a key that identifies a symbol in a set.
 *
 * @param symbol - Symbol of a program.
 * @returns The checker filename and symbol index.
 */
function symbolKey(symbol: BoundSymbol): string {
  return `${symbol.file}#${symbol.index}`;
}
