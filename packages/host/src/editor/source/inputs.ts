import type {
  CallExpression,
  Expression,
  Node,
  ObjectExpression,
  ObjectProperty,
  TemplateElement,
} from "@oxc-project/types";
import type {
  NativeAssetRecord,
  NativeCandidateContext,
  NativeLintComment,
  NativeProjectSession,
} from "@stillwind/native";
import type { PreparedSource } from "@stillwind/projection";

import type { ModuleAnalysis } from "../../compilation/request.ts";
import { GeneratedPreviews, type PreviewSite } from "../previews.ts";
import { SourceBindings, type BindingsCache } from "./bindings.ts";
import { decodeLiteral, type UtilityLiteral } from "./literal.ts";
import { classifyInput, type InputOrder } from "./order.ts";
import {
  isDataProperty,
  isPropertyAccess,
  isPropertyAssignment,
  isStringLike,
  isWrapper,
  literalToken,
  propertyName,
  walk,
  type StringLike,
  type SyntaxTree,
} from "./syntax.ts";

/**
 * An array, argument list, or object written directly in a style input.
 */
export interface StyleInputContainer {
  /** Prepared source whose original text supplies the inputs to reorder. */
  source: PreparedSource;
  /** Node of the source's tree. Use `SourceIndex.range` to obtain original document coordinates. */
  node: Node & { type: "ArrayExpression" | "CallExpression" | "ObjectExpression" };
}

/**
 * Shared editor state that {@link SourceIndex} reads and fills, in addition to the binder state.
 * Passing a cache also defers CSS preview rendering until a query needs it.
 */
export interface SourceIndexCache extends BindingsCache {
  /** Literals and containers indexed per module, with the original buffer and parsed tree. */
  indexed?: Map<
    string,
    {
      code: string;
      tree: SyntaxTree;
      literals: UtilityLiteral[];
      containers: StyleInputContainer[];
    }
  >;
}

/**
 * Indexes utility literals and sortable inputs in a fixed source graph.
 */
export class SourceIndex {
  /** Generated occurrences and replacement plans captured from the same source graph. */
  readonly previews: GeneratedPreviews;

  /** Indexed literals in discovery order, with fixed source boundaries. */
  readonly literals: readonly Readonly<UtilityLiteral>[];

  readonly #literals: UtilityLiteral[] = [];

  /** Fixed direct inputs eligible for grouping, including nested containers. */
  readonly containers: readonly Readonly<StyleInputContainer>[];

  readonly #containers: StyleInputContainer[] = [];

  /** Binder and source ranges shared by all indexed inputs. */
  readonly #bindings: SourceBindings;

  /**
   * Captures generated previews, rescans graph sources for producer records unless the cache keeps
   * their scans, and binds aliases.
   * Trees use projected text when present. Editor ranges address original buffers.
   * Source scanning updates the session's source registry and can replace reports for a failed scan.
   *
   * @param graph - Original buffers and resolved dependencies for the analyzed source revisions.
   * Its prepared sources must remain unchanged while the index is used.
   * @param session - Session whose analyses for modules match these revisions. Captures are taken
   * before rescanning, and later queries use the captured plans and the in-memory trees.
   * @param modules - Module IDs successfully compiled from these buffers. Failed scans have no capture.
   * @param cache - Editor state shared with other indexes of the same project revision. With a cache,
   * previews are captured without CSS until {@link GeneratedPreviews.ensureRendered} runs.
   * @throws If source transport, a projection map, or an original UTF-8 boundary is invalid.
   */
  constructor(
    graph: Pick<ModuleAnalysis, "sources" | "dependencies">,
    session: NativeProjectSession,
    modules: readonly string[],
    cache?: SourceIndexCache,
  ) {
    this.previews = new GeneratedPreviews(graph, session, modules, !cache);
    this.#bindings = new SourceBindings(graph, session, cache);

    for (const { source, tree } of this.#bindings.files.values()) {
      // A shared tree with the same buffer yields the same literals. Copies take this graph's
      // prepared source.
      const cachedIndex = cache?.indexed?.get(source.moduleId);
      if (cachedIndex && cachedIndex.code === source.document.code && cachedIndex.tree === tree) {
        for (const literal of cachedIndex.literals) {
          this.#literals.push({ ...literal, source });
        }
        for (const container of cachedIndex.containers) {
          this.#containers.push({ ...container, source });
        }
        continue;
      }
      const literalStart = this.#literals.length;
      const containerStart = this.#containers.length;
      walk(tree, (node) => {
        if (
          node.type === "TaggedTemplateExpression" &&
          node.quasi.expressions.length === 0 &&
          this.asset(source, node.tag)?.identity.kind === "ref"
        ) {
          this.#literal(source, tree, node.quasi as StringLike, "", "elementVariants");
          return;
        }

        if (node.type !== "CallExpression") {
          return;
        }
        if (this.asset(source, node.callee)?.identity.kind === "ref") {
          const [argument] = node.arguments;
          if (node.arguments.length === 1 && isStringLike(argument)) {
            this.#literal(source, tree, argument, "", "elementVariants");
          }
          return;
        }

        const asset = this.asset(source, node);
        if (asset?.identity.kind === "style" || this.#bindings.styleImport(source, node.callee)) {
          if (node.arguments.length > 1) {
            this.#containers.push({
              source,
              node,
            });
          }
          for (const argument of node.arguments) {
            this.#input(source, tree, argument);
          }
          return;
        }
        if (
          asset?.identity.kind === "keyframes" ||
          this.#bindings.producer(source, node.callee, "keyframes")
        ) {
          this.#keyframes(source, tree, node.arguments[0]);
          return;
        }
        if (
          asset?.identity.kind === "viewTransition" ||
          this.#bindings.producer(source, node.callee, "viewTransition")
        ) {
          const body = node.arguments[0];
          if (body?.type === "ObjectExpression") {
            for (const property of body.properties) {
              if (!isPropertyAssignment(property) || property.computed) {
                continue;
              }
              if (
                ["group", "old", "new", "imagePair"].includes(propertyName(property)) &&
                isStringLike(property.value)
              ) {
                this.#literal(source, tree, property.value, "", "viewTransitionUtilities");
              }
            }
          }
          return;
        }
        if (this.#bindings.producer(source, node.callee, "css")) {
          const inputs: Node[] = [...node.arguments];
          const options = inputs.at(-1);
          const anchored =
            options !== undefined &&
            isCssOptions(options) &&
            options.properties.some(
              (property) => isPropertyAssignment(property) && propertyName(property) === "selector",
            );
          if (options !== undefined && isCssOptions(options)) {
            inputs.pop();
            for (const property of options.properties) {
              if (
                isPropertyAssignment(property) &&
                propertyName(property) === "template" &&
                isStringLike(property.value)
              ) {
                this.#literal(source, tree, property.value, "", "cssTemplate");
              }
            }
          }
          for (const input of inputs) {
            this.#cssInput(source, tree, input, "", anchored ? "anchoredDocument" : "document");
          }
          return;
        }
        if (this.#bindings.producer(source, node.callee, "media")) {
          for (const argument of node.arguments) {
            if (isStringLike(argument)) {
              this.#literal(source, tree, argument, "", "mediaVariants");
            }
          }
          return;
        }
        if (this.#bindings.producer(source, node.callee, "when")) {
          for (const argument of node.arguments) {
            if (isStringLike(argument)) {
              this.#literal(source, tree, argument, "", "elementVariants");
            }
          }
          return;
        }
        if (this.#bindings.producer(source, node.callee, "recipe")) {
          this.#recipe(source, tree, node);
          return;
        }
        if (this.asset(source, node.callee)?.identity.kind === "keyframes") {
          const options = node.arguments[0];
          if (isStringLike(options)) {
            this.#literal(source, tree, options, "", "animationOptions");
          }
        }
      });

      // Only literals at a captured input site with a context are recorded, so a module without
      // such a site needs no walk.
      if (
        this.previews
          .sites(source)
          .some((site) => site.native.kind === "input" && site.native.context)
      ) {
        walk(tree, (node) => {
          let literal: StringLike | TemplateElement;
          if (isStringLike(node)) {
            literal = node;
          } else if (
            node.type === "TemplateElement" &&
            node.parent?.type === "TemplateLiteral" &&
            node.parent.expressions.length > 0
          ) {
            literal = node;
          } else {
            return;
          }
          const range = this.range(source, literalToken(tree, literal));
          const site = range && this.previews.input(source, ...range);
          if (site?.native.context) {
            this.#literal(source, tree, literal, "", site.native.context, site);
          }
        });
      }
      cache?.indexed?.set(source.moduleId, {
        code: source.document.code,
        tree,
        literals: this.#literals.slice(literalStart),
        containers: this.#containers.slice(containerStart),
      });
    }

    this.literals = this.#literals;
    this.containers = this.#containers;
  }

  /**
   * Indexes literal frame utilities and quoted condition keys in an authored keyframes body.
   * Nested object bodies retain definition contexts. Computed properties, nonliteral frame
   * values, and missing bodies add no literals.
   *
   * @param source - Prepared source stored in this index.
   * @param tree - Tree of `source`.
   * @param node - Body in that tree, or undefined for a missing argument.
   * Recognized quoted conditions and frame utilities are appended to `literals`.
   */
  #keyframes(source: PreparedSource, tree: SyntaxTree, node: Node | undefined): void {
    if (node?.type !== "ObjectExpression") {
      return;
    }

    for (const property of node.properties) {
      if (!isPropertyAssignment(property) || property.computed) {
        continue;
      }

      const name = propertyName(property);
      if (name.endsWith(":") || property.value.type === "ObjectExpression") {
        if (isStringLike(property.key)) {
          this.#literal(source, tree, property.key, "", "definitionVariants");
        }
        this.#keyframes(source, tree, property.value);
      } else if (
        /^(?:from|to|(?:\d+(?:\.\d+)?%)(?:\s*,\s*\d+(?:\.\d+)?%)*)$/.test(name) &&
        isStringLike(property.value)
      ) {
        this.#literal(source, tree, property.value, "", "keyframesFrame");
      }
    }
  }

  /**
   * Classifies direct input syntax and bound identities without reading base bodies or CSS.
   * Arrays and objects receive a category only when all children share one non-ref category.
   *
   * @param source - Prepared source stored in this index.
   * @param node - Input or property in that source's tree, or null for an array hole.
   * @returns The grouping category, or a barrier for unknown, mixed, empty, or computed input.
   * Ref markers and supported projection calls share the declaration's opaque identity.
   */
  inputOrder(source: PreparedSource, node: Node | null): InputOrder {
    return classifyInput(source, node, (source, node) => this.asset(source, node));
  }

  /**
   * Maps a tree node to an exact range in its original document.
   * For projections, an anchor is accepted only when the intervening and selected text match
   * the original buffer. A conflicting mapping at the node's start prevents fallback to an anchor.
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
    return this.#bindings.range(source, node);
  }

  /**
   * Returns the parsed tree of a source in this index.
   *
   * @param source - Prepared source of this index.
   * @returns The tree, or undefined for a source outside the index.
   */
  tree(source: PreparedSource): SyntaxTree | undefined {
    return this.#bindings.files.get(source.checkerFileName.replaceAll("\\", "/"))?.tree;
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
    return this.#bindings.asset(source, node);
  }

  /**
   * Follows a stable variable or import reference to its initializer expression.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Reference expression to resolve.
   * @returns The declaring source and initializer expression, or undefined when unresolved.
   */
  initializer(
    source: PreparedSource,
    node: Node,
  ): { source: PreparedSource; node: Expression } | undefined {
    return this.#bindings.initializer(source, node);
  }

  /**
   * Recognizes a call of an imported Stillwind style producer or of one of its methods,
   * such as `style()` or `style.when()`.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Call in that tree.
   * @returns Whether the callee is a supported `style` import or a method of one.
   */
  styleCall(source: PreparedSource, node: CallExpression): boolean {
    return (
      this.#bindings.styleImport(source, node.callee) ||
      (isPropertyAccess(node.callee) && this.#bindings.styleImport(source, node.callee.object))
    );
  }

  /**
   * Returns the comments that contain `swlint-*` directives in `source`'s original buffer.
   *
   * @param source - Prepared source of this index.
   * @returns Comment bodies in original UTF-8 byte offsets, or an empty list when the scan
   * failed. Callers must keep the returned list unchanged.
   */
  lintComments(source: PreparedSource): NativeLintComment[] {
    return this.#bindings.lintComments(source);
  }

  /**
   * Finds a captured expression contribution at `node` in `source`'s tree.
   * Exact non-input ranges take precedence; calls then try their receiver's use site.
   * Invalid sites remain identifiable.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param node - Expression or call in this index.
   * @returns A shared captured occurrence, or undefined for unmapped or unrecognized expressions.
   * Callers must keep the returned site unchanged.
   */
  previewSite(source: PreparedSource, node: Node): PreviewSite | undefined {
    const range = this.range(source, node);
    if (!range) {
      return undefined;
    }

    const sites = this.previews.sites(source);
    const exact = sites.find(
      (site) => site.native.kind !== "input" && site.start === range[0] && site.end === range[1],
    );
    if (exact || node.type !== "CallExpression") {
      return exact;
    }

    const receiver = isPropertyAccess(node.callee) ? node.callee.object : node.callee;
    const receiverRange = this.range(source, receiver);
    return receiverRange
      ? sites.find(
          (site) =>
            site.native.kind === "use" &&
            site.start === receiverRange[0] &&
            site.end === receiverRange[1],
        )
      : undefined;
  }

  /**
   * Finds the smallest mapped node that contains an original document position.
   *
   * @param source - Prepared source whose checker filename selects a file in this index.
   * @param offset - Original UTF-16 cursor offset. Containment uses half-open ranges.
   * @returns The containing node, or undefined when the file is absent or no mapped node
   * contains the position. A position at a node's exclusive end does not select that node.
   */
  nodeAt(source: PreparedSource, offset: number): Node | undefined {
    return this.#bindings.nodeAt(source, offset);
  }

  /**
   * Indexes the static utility literals of one `style.css()` input with their group keys.
   * String-literal keys are recorded as variant keys. Runtime values and computed keys add
   * no literals.
   *
   * @param source - Prepared source stored in this index.
   * @param tree - Tree of `source`.
   * @param node - Input in that tree.
   * @param prefix - Variants of the enclosing groups, each ending in `:`.
   * @param context - Input role of the call: `anchoredDocument` when it has a `selector`
   * option, and `document` otherwise.
   */
  #cssInput(
    source: PreparedSource,
    tree: SyntaxTree,
    node: Node | null,
    prefix: string,
    context: "document" | "anchoredDocument",
  ): void {
    if (isStringLike(node)) {
      this.#literal(source, tree, node, prefix, context);
      return;
    }
    if (node?.type === "ArrayExpression") {
      for (const element of node.elements) {
        this.#cssInput(source, tree, element, prefix, context);
      }
      return;
    }
    if (isWrapper(node, false)) {
      this.#cssInput(source, tree, node.expression, prefix, context);
      return;
    }
    if (node?.type === "ObjectExpression") {
      for (const property of node.properties) {
        if (!isPropertyAssignment(property) || property.computed) {
          continue;
        }
        this.#key(source, tree, property, prefix, context);
        const name = propertyName(property);
        if (name === "" || name.endsWith(":")) {
          this.#cssInput(
            source,
            tree,
            property.value,
            name === ":" ? prefix : prefix + name,
            context,
          );
        }
      }
    }
  }

  /**
   * Records literals and sortable containers in recognized direct style input syntax.
   * Arrays and both conditional branches are traversed. Logical `&&`, `||`, and `??`
   * expressions contribute only their right operand, and unrecognized syntax adds nothing.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param tree - Tree of `source`.
   * @param node - Input expression to inspect, or null for an array hole. Object properties
   * ending in `:` contribute their values under the accumulated group variants. The keys `""`
   * and `":"` add no variants. String-literal keys are recorded as variant keys.
   * @param prefix - Decoded enclosing variants, including trailing colons. Nested group
   * names are appended before their literals are recorded.
   */
  #input(source: PreparedSource, tree: SyntaxTree, node: Node | null, prefix = ""): void {
    if (!node) {
      return;
    }
    if (isStringLike(node)) {
      this.#literal(source, tree, node, prefix);
      return;
    }
    if (node.type === "TemplateLiteral") {
      for (const quasi of node.quasis) {
        this.#literal(source, tree, quasi, prefix);
      }
      return;
    }
    if (node.type === "ArrayExpression") {
      this.#containers.push({
        source,
        node,
      });
      for (const element of node.elements) {
        this.#input(source, tree, element, prefix);
      }
      return;
    }
    if (node.type === "ConditionalExpression") {
      this.#input(source, tree, node.consequent, prefix);
      this.#input(source, tree, node.alternate, prefix);
      return;
    }
    if (node.type === "LogicalExpression") {
      this.#input(source, tree, node.right, prefix);
      return;
    }
    if (isWrapper(node, false)) {
      this.#input(source, tree, node.expression, prefix);
      return;
    }
    if (node.type === "MemberExpression") {
      this.#table(source, tree, node.object, prefix);
      return;
    }
    if (node.type === "ObjectExpression") {
      this.#containers.push({
        source,
        node,
      });
      for (const property of node.properties) {
        if (!isPropertyAssignment(property) || property.computed) {
          continue;
        }
        this.#key(source, tree, property, prefix, "utility");
        const name = propertyName(property);
        if (name !== "" && !name.endsWith(":")) {
          continue;
        }
        this.#input(source, tree, property.value, name === ":" ? prefix : prefix + name);
      }
    }
  }

  /**
   * Records the literal values of an array or object literal that a style input indexes.
   * Literal spreads are traversed, and keys are not utilities. A table is not a sortable
   * container, because reordering its entries would change which entry an index selects.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param tree - Tree of `source`.
   * @param node - Receiver of the lookup. Other receivers add nothing.
   * @param prefix - Decoded enclosing group variants, including trailing colons.
   */
  #table(source: PreparedSource, tree: SyntaxTree, node: Node, prefix: string): void {
    while (isWrapper(node, false)) {
      node = node.expression;
    }
    const values: (Node | null)[] = node.type === "ArrayExpression" ? [...node.elements] : [];
    if (node.type === "ObjectExpression") {
      for (const property of node.properties) {
        if (isPropertyAssignment(property)) {
          values.push(property.value);
        } else if (property.type === "SpreadElement") {
          this.#table(source, tree, property.argument, prefix);
        }
      }
    }
    for (const value of values) {
      if (value?.type === "SpreadElement") {
        this.#table(source, tree, value.argument, prefix);
      } else if (isStringLike(value)) {
        this.#literal(source, tree, value, prefix);
      }
    }
  }

  /**
   * Records a string-literal object key as a variant key. A key that is complete, incomplete,
   * empty, or `":"` is recorded, so completion can suggest variants while the key is written.
   * `class`, `className`, and custom-property keys are not variant keys.
   *
   * @param source - Prepared source whose tree contains `property`.
   * @param tree - Tree of `source`.
   * @param property - Property of an object written directly in a style input.
   * @param prefix - Decoded variants of the enclosing keys, each ending in `:`.
   * @param context - Input role of the values that the key applies to.
   */
  #key(
    source: PreparedSource,
    tree: SyntaxTree,
    property: ObjectProperty,
    prefix: string,
    context: NativeCandidateContext,
  ): void {
    const name = property.key;
    if (!isStringLike(name)) {
      return;
    }
    const text = propertyName(property);
    if (text === "class" || text === "className" || text.startsWith("--")) {
      return;
    }
    const literal = this.#literal(source, tree, name, prefix, context);
    if (literal) {
      literal.key = true;
    }
  }

  /**
   * Records the variant keys of a `style.recipe()` call. The compiler captures the utility
   * literals of the call, so this method adds only keys.
   *
   * @param source - Prepared source whose tree contains `call`.
   * @param tree - Tree of `source`.
   * @param call - Call whose callee is the `recipe` method of a Stillwind style import.
   * Keys are read from the base input, which is the first argument or, when a configuration is
   * the only argument, its `base` field, from each value of `slots`, from each option of
   * `variants`, and from the `class` and `className` inputs of `compoundVariants` and
   * `compoundSlots`. With `slots`, an object whose keys all name slots is read slot by slot.
   * Other syntax adds nothing.
   */
  #recipe(source: PreparedSource, tree: SyntaxTree, call: CallExpression): void {
    let base: Node | undefined = call.arguments[0];
    let config: Node | undefined = call.arguments[1];
    if (call.arguments.length === 1 && base && isRecipeDefinition(base)) {
      config = base;
      base = undefined;
    }
    if (config?.type !== "ObjectExpression") {
      this.#recipeInput(source, tree, base, "");
      return;
    }
    const entries = config.properties.filter(
      (property): property is ObjectProperty =>
        isPropertyAssignment(property) && !property.computed,
    );
    this.#recipeInput(
      source,
      tree,
      base ?? entries.find((property) => propertyName(property) === "base")?.value,
      "",
    );
    const slots = new Set<string>();
    for (const property of entries) {
      if (propertyName(property) === "slots" && property.value.type === "ObjectExpression") {
        slots.add("base");
        for (const slot of property.value.properties) {
          if (isPropertyAssignment(slot) && !slot.computed) {
            slots.add(propertyName(slot));
            this.#recipeInput(source, tree, slot.value, "");
          }
        }
      }
    }
    for (const property of entries) {
      const name = propertyName(property);
      const value = property.value;
      if (name === "variants" && value.type === "ObjectExpression") {
        for (const axis of value.properties) {
          if (isPropertyAssignment(axis) && axis.value.type === "ObjectExpression") {
            for (const option of axis.value.properties) {
              if (isPropertyAssignment(option)) {
                this.#recipeSlotInput(source, tree, option.value, slots);
              }
            }
          }
        }
      } else if (
        (name === "compoundVariants" || name === "compoundSlots") &&
        value.type === "ArrayExpression"
      ) {
        for (const compound of value.elements) {
          if (compound?.type !== "ObjectExpression") {
            continue;
          }
          for (const entry of compound.properties) {
            if (
              isPropertyAssignment(entry) &&
              !entry.computed &&
              ["class", "className"].includes(propertyName(entry))
            ) {
              this.#recipeSlotInput(
                source,
                tree,
                entry.value,
                name === "compoundVariants" ? slots : new Set(),
              );
            }
          }
        }
      }
    }
  }

  /**
   * Records the variant keys in a recipe input that may select inputs by slot.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param tree - Tree of `source`.
   * @param node - An input for the `base` slot, or an object whose keys all name slots.
   * @param slots - Declared slot names including `base`, or an empty set without slots.
   */
  #recipeSlotInput(
    source: PreparedSource,
    tree: SyntaxTree,
    node: Node,
    slots: ReadonlySet<string>,
  ): void {
    if (
      slots.size > 0 &&
      node.type === "ObjectExpression" &&
      node.properties.length > 0 &&
      node.properties.every(
        (property) =>
          isPropertyAssignment(property) && !property.computed && slots.has(propertyName(property)),
      )
    ) {
      for (const property of node.properties) {
        this.#recipeInput(source, tree, (property as ObjectProperty).value, "");
      }
      return;
    }
    this.#recipeInput(source, tree, node, "");
  }

  /**
   * Records the variant keys in one recipe utility input, including keys in nested arrays and
   * variant groups.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param tree - Tree of `source`.
   * @param node - recipe input, or undefined for an omitted argument.
   * @param prefix - Decoded variants of the enclosing keys, each ending in `:`.
   */
  #recipeInput(
    source: PreparedSource,
    tree: SyntaxTree,
    node: Node | null | undefined,
    prefix: string,
  ): void {
    while (isWrapper(node, false)) {
      node = node.expression;
    }
    if (node?.type === "ArrayExpression") {
      for (const element of node.elements) {
        this.#recipeInput(source, tree, element, prefix);
      }
      return;
    }
    if (node?.type === "ObjectExpression") {
      for (const property of node.properties) {
        if (!isPropertyAssignment(property) || property.computed) {
          continue;
        }
        this.#key(source, tree, property, prefix, "utility");
        const name = propertyName(property);
        if (name === "" || name.endsWith(":")) {
          this.#recipeInput(source, tree, property.value, name === ":" ? prefix : prefix + name);
        }
      }
    }
  }

  /**
   * Records decoded content and original UTF-16 boundaries for a literal in `source`'s tree.
   * A captured `site` overrides an existing entry's context and plan at the same content start.
   * Unmapped ranges or decoding that disagrees with the parsed value add nothing.
   *
   * @param source - Prepared source whose tree contains `node`.
   * @param tree - Tree of `source`.
   * @param node - String literal, template without substitutions, or template text whose raw
   * spelling supplies the source boundaries.
   * @param prefix - Decoded enclosing group variants, including trailing colons.
   * @param context - Input role stored with a new entry. Defaults to ordinary utilities.
   * @param site - Optional captured input. An existing entry keeps its prefix and boundaries
   * when this site replaces its context and plan.
   * @returns The new entry, or undefined when the literal is unmapped, cannot be decoded, or
   * already has an entry.
   */
  #literal(
    source: PreparedSource,
    tree: SyntaxTree,
    node: StringLike | TemplateElement,
    prefix: string,
    context: NativeCandidateContext = "utility",
    site?: PreviewSite,
  ): UtilityLiteral | undefined {
    const token = literalToken(tree, node);
    const range = this.range(source, token);
    if (!range || token.text === undefined) {
      return undefined;
    }

    const raw = source.document.code.slice(...range);
    // A literal that the repaired parse closed has no closing delimiter in the buffer.
    const suffix = token.end > tree.limit ? 0 : token.closing;
    const content = raw.slice(1, suffix ? -suffix : undefined);
    const decoded = decodeLiteral(content, range[0] + 1);
    if (decoded?.text === token.text) {
      const previous = this.#literals.find(
        (literal) => literal.source === source && literal.boundaries[0] === decoded.boundaries[0],
      );
      if (previous) {
        if (site) {
          previous.context = context;
          previous.site = site;
        }
        return undefined;
      }

      const literal: UtilityLiteral = {
        source,
        quote: token.quote,
        continued: token.continued,
        prefix,
        context,
        site,
        ...decoded,
      };
      this.#literals.push(literal);
      return literal;
    }
    return undefined;
  }
}

/** Fields of a `style.recipe()` configuration object. */
const recipeConfigFields = new Set([
  "base",
  "slots",
  "variants",
  "defaultVariants",
  "compoundVariants",
  "compoundSlots",
]);

/**
 * Recognizes a configuration object passed as the only argument of `style.recipe()`. A base
 * input object has only the keys `""`, `--*`, and keys that end with `:`, so one static key that
 * names a configuration field selects the configuration form.
 *
 * @param node - The only argument of a `style.recipe()` call.
 * @returns Whether the compiler reads the argument as the configuration rather than the base.
 */
function isRecipeDefinition(node: Node): node is ObjectExpression {
  return (
    node.type === "ObjectExpression" &&
    node.properties.some(
      (property) =>
        isDataProperty(property) &&
        !property.computed &&
        recipeConfigFields.has(propertyName(property)),
    )
  );
}

/**
 * Recognizes the options object of `style.css()`: an object literal whose properties
 * all have the name `template` or `selector`.
 *
 * @param node - Last argument of a `style.css()` call.
 * @returns Whether the compiler reads the argument as options rather than an input.
 */
function isCssOptions(node: Node): node is ObjectExpression {
  return (
    node.type === "ObjectExpression" &&
    node.properties.length > 0 &&
    node.properties.every(
      (property) =>
        isPropertyAssignment(property) &&
        !property.computed &&
        ["template", "selector"].includes(propertyName(property)),
    )
  );
}
