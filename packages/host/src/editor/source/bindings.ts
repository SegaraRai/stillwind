import type {
  NativeAssetRecord,
  NativeLintComment,
  NativeModuleSummary,
  NativeProjectSession,
} from "@stillwind/native";
import type { PreparedSource } from "@stillwind/projection";
import ts from "typescript-6";

import type { PreparedGraph } from "../../compilation/project.ts";
import type { ModuleAnalysis } from "../../compilation/request.ts";
import { projectionPoints } from "../../semantics/checker-source.ts";

/** In-memory binder program over fixed sources, with the symbols that assignments change. */
export interface BindingsProgram {
  /** Parsed checker ASTs keyed by checker filename, with the text each was parsed from. */
  files: Map<string, { text: string; ast: ts.SourceFile }>;
  /** Binder for the files above. */
  checker: ts.TypeChecker;
  /** Symbols found in assignment or increment/decrement targets in any file of the program. */
  mutated: Set<ts.Symbol>;
}

/**
 * Scan results and a binder program that editor snapshots of one unchanged project revision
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
   * Binder over the whole project graph. A binder uses it only when every one of its source
   * texts matches. Assignments in any file of the project graph then exclude a symbol from
   * stable aliases.
   */
  program?: BindingsProgram;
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
      /** Prepared source that owns this AST and its projection correspondences. */
      source: PreparedSource;
      /** AST parsed from direct source text or the prepared projection. */
      ast: ts.SourceFile;
    }
  >();

  /** Producers keyed first by module identity, then by `start:end` in original UTF-16 coordinates. */
  readonly #assets = new Map<string, Map<string, NativeAssetRecord>>();

  /** Comments with `swlint-*` directives keyed by module identity, from each source's scan. */
  readonly #lintComments = new Map<string, NativeLintComment[]>();

  /** Resolved producers and cached misses for nodes in the captured checker ASTs. */
  readonly #nodeAssets = new WeakMap<ts.Node, NativeAssetRecord | undefined>();

  /** Projection points of each source, keyed by module identity. */
  readonly #points = new Map<string, ProjectionPoints>();

  /** Binder over the in-memory files and the graph's resolved import dependencies. */
  readonly #checker: ts.TypeChecker;

  /** Symbols found in assignment or increment/decrement targets, excluded from stable aliases. */
  readonly #mutated: Set<ts.Symbol>;

  /**
   * Parses sources, scans declaration records, and binds imports without reading disk.
   *
   * @param graph - Fixed sources and resolved dependencies from one analysis. Do not mutate its sources.
   * @param session - Session used to scan those sources. Capture previews before constructing this binder.
   * @param cache - Scan results and binder program shared with other binders of the same project
   * revision. A source whose scan the cache or the project keeps is not scanned again.
   * @throws If source scanning or projection mapping fails.
   */
  constructor(
    graph: Pick<ModuleAnalysis, "sources" | "dependencies">,
    session: NativeProjectSession,
    cache?: BindingsCache,
  ) {
    for (const source of graph.sources) {
      const text = source.kind === "direct" ? source.document.code : source.projection.code;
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
        cache.program = buildBindingsProgram(full.sources, full.dependencies);
      }
    }

    const shared = cache?.program;
    const canReuseShared =
      shared !== undefined &&
      graph.sources.every((source) => {
        const text = source.kind === "direct" ? source.document.code : source.projection.code;
        const entry = shared.files.get(checkerName(source.checkerFileName));
        return entry !== undefined && entry.text === text;
      });

    if (canReuseShared) {
      for (const source of graph.sources) {
        const fileName = checkerName(source.checkerFileName);
        this.files.set(fileName, {
          source,
          ast: shared.files.get(fileName)!.ast,
        });
      }
      this.#checker = shared.checker;
      this.#mutated = shared.mutated;
      return;
    }

    const built = buildBindingsProgram(graph.sources, graph.dependencies);
    for (const source of graph.sources) {
      const fileName = checkerName(source.checkerFileName);
      this.files.set(fileName, {
        source,
        ast: built.files.get(fileName)!.ast,
      });
    }
    this.#checker = built.checker;
    this.#mutated = built.mutated;
  }

  /**
   * Recognizes a direct method of an imported Stillwind style producer.
   * Other property accesses with the same spelling do not establish producer authority.
   *
   * @param node - Expression in one of this index's checker ASTs.
   * @param name - Exact method spelling, such as `keyframes` or `viewTransition`.
   * @returns Whether the receiver is a supported value import of `style` and the method matches.
   */
  producer(node: ts.Expression, name: string): boolean {
    return (
      ts.isPropertyAccessExpression(node) &&
      node.name.text === name &&
      this.styleImport(node.expression)
    );
  }

  /**
   * Checks direct named imports of `style` and namespace accesses to that export.
   *
   * @param node - Expression in this index's checker ASTs. Supported imports come from
   * Stillwind's framework and vanilla entrypoints.
   * @returns Whether a value import establishes that producer. Type-only imports and symbols
   * marked as mutated fail this check.
   */
  styleImport(node: ts.Expression): boolean {
    const namespace = ts.isPropertyAccessExpression(node) && node.name.text === "style";
    if (!ts.isIdentifier(node) && !(namespace && ts.isIdentifier(node.expression))) {
      return false;
    }

    const symbol = this.#checker.getSymbolAtLocation(namespace ? node.expression : node);
    if (!symbol || this.#mutated.has(symbol)) {
      return false;
    }

    return !!symbol.declarations?.some((declaration) => {
      if (
        namespace
          ? !ts.isNamespaceImport(declaration)
          : !ts.isImportSpecifier(declaration) ||
            (declaration.propertyName ?? declaration.name).text !== "style" ||
            declaration.isTypeOnly
      ) {
        return false;
      }

      const owner = ts.isNamespaceImport(declaration)
        ? declaration.parent.parent
        : declaration.parent.parent.parent;
      return (
        ts.isImportDeclaration(owner) &&
        owner.importClause?.phaseModifier !== ts.SyntaxKind.TypeKeyword &&
        ts.isStringLiteral(owner.moduleSpecifier) &&
        /^stillwind\/(?:alpine|astro|lit|preact|qwik|react|solid|svelte|vanilla|vue)$/.test(
          owner.moduleSpecifier.text,
        )
      );
    });
  }

  /**
   * Maps a checker node to an exact range in its original document.
   * For projections, an anchor is accepted only when the intervening and selected text match
   * the original buffer. A conflicting mapping at the node's start prevents fallback to an anchor.
   *
   * @param source - Prepared source whose checker AST contains `node`.
   * @param node - Node from this index, with leading trivia excluded from its selected range.
   * @returns Inclusive start and exclusive end in original UTF-16 coordinates, or undefined
   * when a projection cannot map the text exactly.
   */
  range(source: PreparedSource, node: ts.Node): [number, number] | undefined {
    const ast = node.getSourceFile();
    const start = node.getStart(ast);
    const end = node.end;
    if (source.kind === "direct") {
      return [start, end];
    }
    const entry = this.#points.get(source.moduleId)!;
    const exact = entry.points.get(start);
    if (exact !== undefined) {
      if (exact === null) {
        return undefined;
      }
      return source.document.code.slice(exact, exact + end - start) === ast.text.slice(start, end)
        ? [exact, exact + end - start]
        : undefined;
    }
    if (entry.anchors?.original !== source.document.code || entry.anchors.generated !== ast.text) {
      entry.anchors = projectionAnchors(entry.points, ast.text, source.document.code);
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
   * Both successful resolutions and misses are cached for the AST node.
   *
   * @param source - Prepared source whose checker AST contains `node`.
   * @param node - Node from this index. Alias chains may reach another source in the same graph.
   * @returns A shared native record that callers must keep unchanged, or undefined when no
   * producer is found. Mutated bindings and cyclic aliases stop alias resolution.
   */
  asset(source: PreparedSource, node: ts.Node): NativeAssetRecord | undefined {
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
   * @param source - Prepared source whose checker AST contains `node`.
   * @param node - Reference expression to resolve.
   * @returns The declaring source and initializer expression, or undefined when `node` does
   * not reference a stable variable initializer.
   */
  initializer(
    source: PreparedSource,
    node: ts.Node,
  ): { source: PreparedSource; node: ts.Expression } | undefined {
    const seen = new Set<ts.Symbol>();
    let currentSource = source;
    let current: ts.Node = node;
    let resolved: { source: PreparedSource; node: ts.Expression } | undefined;
    for (;;) {
      while (
        ts.isParenthesizedExpression(current) ||
        ts.isAsExpression(current) ||
        ts.isSatisfiesExpression(current) ||
        ts.isNonNullExpression(current)
      ) {
        current = current.expression;
      }
      if (ts.isPropertyAccessExpression(current) && ts.isIdentifier(current.expression)) {
        const receiver = this.#checker.getSymbolAtLocation(current.expression);
        if (!receiver?.declarations?.some(ts.isNamespaceImport)) {
          return resolved;
        }
      } else if (!ts.isIdentifier(current)) {
        return resolved;
      }
      let symbol = this.#checker.getSymbolAtLocation(current);
      if (!symbol || this.#mutated.has(symbol) || seen.has(symbol)) {
        return resolved;
      }
      seen.add(symbol);
      if (symbol.flags & ts.SymbolFlags.Alias) {
        symbol = this.#checker.getAliasedSymbol(symbol);
        if (this.#mutated.has(symbol) || seen.has(symbol)) {
          return resolved;
        }
        seen.add(symbol);
      }
      const declaration = symbol.valueDeclaration;
      if (!declaration || !ts.isVariableDeclaration(declaration) || !declaration.initializer) {
        return resolved;
      }
      const owner = this.files.get(declaration.getSourceFile().fileName)?.source;
      if (!owner) {
        return resolved;
      }
      currentSource = owner;
      current = declaration.initializer;
      resolved = { source: currentSource, node: declaration.initializer };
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
   * @param source - Prepared source whose checker AST contains `node`.
   * @param node - Expression to resolve, including supported TypeScript wrappers.
   * @param seen - Symbols already visited in the current chain. Visited symbols are added
   * even when resolution fails, so a separate chain needs a fresh set.
   * @returns The native record reached by the chain, or undefined for mutated, cyclic,
   * missing, or unsupported bindings.
   */
  #resolveAsset(
    source: PreparedSource,
    node: ts.Node,
    seen: Set<ts.Symbol>,
  ): NativeAssetRecord | undefined {
    const range = this.range(source, node);
    if (range) {
      const found = this.#assets.get(source.moduleId)?.get(`${range[0]}:${range[1]}`);
      if (found) {
        return found;
      }
    }
    if (
      ts.isParenthesizedExpression(node) ||
      ts.isAsExpression(node) ||
      ts.isSatisfiesExpression(node) ||
      ts.isNonNullExpression(node)
    ) {
      return this.#resolveAsset(source, node.expression, seen);
    }
    if (ts.isPropertyAccessExpression(node) && ts.isIdentifier(node.expression)) {
      const receiver = this.#checker.getSymbolAtLocation(node.expression);
      if (!receiver?.declarations?.some(ts.isNamespaceImport)) {
        return undefined;
      }
    } else if (!ts.isIdentifier(node)) {
      return undefined;
    }
    let symbol = this.#checker.getSymbolAtLocation(node);
    if (!symbol || this.#mutated.has(symbol) || seen.has(symbol)) {
      return undefined;
    }
    seen.add(symbol);
    if (symbol.flags & ts.SymbolFlags.Alias) {
      symbol = this.#checker.getAliasedSymbol(symbol);
      if (this.#mutated.has(symbol) || seen.has(symbol)) {
        return undefined;
      }
      seen.add(symbol);
    }
    const declaration = symbol.valueDeclaration;
    if (declaration && ts.isVariableDeclaration(declaration) && declaration.initializer) {
      const owner = this.files.get(declaration.getSourceFile().fileName)?.source;
      return owner ? this.#resolveAsset(owner, declaration.initializer, seen) : undefined;
    }
    return undefined;
  }

  /**
   * Finds the smallest mapped AST node that contains an original document position.
   *
   * @param source - Prepared source whose checker filename selects a file in this index.
   * @param offset - Original UTF-16 cursor offset. Containment uses half-open ranges.
   * @returns The containing node, or undefined when the file is absent or no mapped node
   * contains the position. A position at a node's exclusive end does not select that node.
   */
  nodeAt(source: PreparedSource, offset: number): ts.Node | undefined {
    const file = this.files.get(checkerName(source.checkerFileName));
    let best: ts.Node | undefined;
    if (file) {
      walk(file.ast, (node) => {
        const range = this.range(source, node);
        if (
          range &&
          range[0] <= offset &&
          offset < range[1] &&
          (!best || node.end - node.pos < best.end - best.pos)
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
 * Visits an AST node before its descendants in TypeScript's child order.
 *
 * @param node - Root of the subtree to traverse.
 * @param visit - Callback for each node. It must preserve the tree during traversal.
 * Returning from the callback does not skip descendants.
 * @throws If the callback throws, traversal stops and propagates that error.
 */
export function walk(node: ts.Node, visit: (node: ts.Node) => void): void {
  visit(node);
  ts.forEachChild(node, (child) => walk(child, visit));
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
 * Builds an in-memory TypeScript program, type checker, and mutated symbol set for a fixed graph.
 *
 * @param sources - Prepared sources. Checker ASTs use projected text when present.
 * @param dependencies - Import links. The first link for an importer and specifier wins, and links
 * without an identity or to a source outside `sources` resolve to nothing.
 * @returns The program parts for `sources`, keyed by checker filename.
 */
function buildBindingsProgram(
  sources: readonly PreparedSource[],
  dependencies: readonly { importer: string; specifier: string; id?: string }[],
): BindingsProgram {
  const files = new Map<string, { text: string; ast: ts.SourceFile; source: PreparedSource }>();
  const byResolverId = new Map<string, string>();
  for (const source of sources) {
    const text = source.kind === "direct" ? source.document.code : source.projection.code;
    const fileName = checkerName(source.checkerFileName);
    const ast = ts.createSourceFile(
      fileName,
      text,
      ts.ScriptTarget.Latest,
      true,
      ts.ScriptKind.TSX,
    );
    files.set(fileName, { text, ast, source });
    byResolverId.set(source.resolverId, fileName);
  }
  const targets = new Map<string, Map<string, string>>();
  for (const dependency of dependencies) {
    if (!dependency.id) {
      continue;
    }
    let bySpecifier = targets.get(dependency.importer);
    if (!bySpecifier) {
      bySpecifier = new Map();
      targets.set(dependency.importer, bySpecifier);
    }
    if (!bySpecifier.has(dependency.specifier)) {
      bySpecifier.set(dependency.specifier, dependency.id);
    }
  }
  const host: ts.CompilerHost = {
    getSourceFile: (name) => files.get(checkerName(name))?.ast,
    getDefaultLibFileName: () => "lib.d.ts",
    writeFile: () => {},
    getCurrentDirectory: () => "/",
    getDirectories: () => [],
    fileExists: (name) => files.has(checkerName(name)),
    readFile: (name) => files.get(checkerName(name))?.ast.text,
    getCanonicalFileName: checkerName,
    useCaseSensitiveFileNames: () => true,
    getNewLine: () => "\n",
    resolveModuleNames: (names, containingFile) => {
      const source = files.get(checkerName(containingFile))?.source;
      const bySpecifier = source ? targets.get(source.resolverId) : undefined;
      return names.map((name) => {
        const targetId = bySpecifier?.get(name);
        const resolvedFileName = targetId ? byResolverId.get(targetId) : undefined;
        return resolvedFileName ? { resolvedFileName, extension: ts.Extension.Tsx } : undefined;
      });
    },
  };
  const program = ts.createProgram(
    [...files.keys()],
    {
      noLib: true,
      allowJs: true,
    },
    host,
  );
  const checker = program.getTypeChecker();
  const mutated = new Set<ts.Symbol>();
  for (const { ast } of files.values()) {
    walk(ast, (node) => {
      const target =
        ts.isBinaryExpression(node) &&
        node.operatorToken.kind >= ts.SyntaxKind.FirstAssignment &&
        node.operatorToken.kind <= ts.SyntaxKind.LastAssignment
          ? node.left
          : (ts.isPrefixUnaryExpression(node) || ts.isPostfixUnaryExpression(node)) &&
              [ts.SyntaxKind.PlusPlusToken, ts.SyntaxKind.MinusMinusToken].includes(node.operator)
            ? node.operand
            : undefined;
      if (target) {
        /**
         * Records symbols in assignment targets that can contain identifier bindings.
         * Property accesses do not mark their receiver as a reassigned binding.
         *
         * @param node - Identifier or supported destructuring subtree of the target.
         * Recognized symbols are added to `mutated`, including nested pattern members.
         */
        const mark = (node: ts.Node): void => {
          if (ts.isIdentifier(node)) {
            const symbol = checker.getSymbolAtLocation(node);
            if (symbol) {
              mutated.add(symbol);
            }
          } else if (
            ts.isArrayLiteralExpression(node) ||
            ts.isObjectLiteralExpression(node) ||
            ts.isPropertyAssignment(node) ||
            ts.isShorthandPropertyAssignment(node) ||
            ts.isSpreadAssignment(node) ||
            ts.isSpreadElement(node) ||
            ts.isParenthesizedExpression(node)
          ) {
            ts.forEachChild(node, mark);
          }
        };
        mark(target);
      }
    });
  }
  return { files, checker, mutated };
}
