import type {
  CallExpression,
  Expression,
  Node,
  ObjectProperty,
  Program,
  StringLiteral,
  TemplateElement,
  TemplateLiteral,
} from "@oxc-project/types";
import { editorSyntax } from "@stillwind/native";
import type { ScriptSyntax } from "@stillwind/projection";

/**
 * A parsed checker buffer, with parent links and the symbols that Oxc bound in it.
 * Offsets count UTF-16 code units of {@link SyntaxTree.text}.
 */
export interface SyntaxTree {
  /** Parsed text. A repaired parse appends closing tokens after {@link SyntaxTree.limit}. */
  text: string;
  /**
   * Exclusive end of the parsed text that came from the buffer. A node that extends past it
   * was closed by the repair, and its range ends here.
   */
  limit: number;
  /** Program whose nodes have `parent` links. A `ChainExpression` is replaced by its element. */
  program: Program;
  /** All nodes of {@link SyntaxTree.program} in depth-first order, parents before children. */
  nodes: readonly Node[];
  /** Symbol index of each resolved identifier reference and each declaring identifier, by start. */
  symbols: ReadonlyMap<number, number>;
  /** Declaring identifier of each symbol, indexed by symbol. */
  declarations: readonly (Node | undefined)[];
  /** Whether a write reference targets each symbol, indexed by symbol. */
  mutated: readonly boolean[];
}

/**
 * Parses a checker buffer with Oxc and binds its identifiers.
 *
 * When the parser stops at a fatal error, the buffer is cut at the end of the error's line, at
 * the error, or at the start of the error's line, in that order. The first cut that parses after
 * the open strings, comments, templates, and brackets are closed is kept, so incomplete input at
 * the cursor still yields the syntax before it. Text after the cut is not parsed.
 *
 * @param text - Direct source text or projected checker text.
 * @param syntax - Dialect and module grammar of the buffer.
 * @returns The tree. A buffer that no cut repairs yields an empty program.
 */
export function parseSyntax(text: string, syntax: ScriptSyntax): SyntaxTree {
  const first = editorSyntax(text, syntax);
  if (first.program !== undefined && first.program !== null) {
    return syntaxTree(text, text.length, first);
  }
  const error = Math.min(first.error ?? 0, text.length);
  const lineEnd = text.slice(error).search(/[\n\r\u2028\u2029]/u);
  const lineStart = text.slice(0, error).search(/[^\n\r\u2028\u2029]*$/u);
  for (const cut of new Set([lineEnd < 0 ? text.length : error + lineEnd, error, lineStart])) {
    const repaired = text.slice(0, cut) + closers(text.slice(0, cut));
    const result = editorSyntax(repaired, syntax);
    if (result.program !== undefined && result.program !== null) {
      return syntaxTree(repaired, cut, result);
    }
  }
  return syntaxTree(text, text.length, {
    program: JSON.stringify({
      type: "Program",
      body: [],
      sourceType: "module",
      hashbang: null,
      start: 0,
      end: text.length,
    }),
    symbols: [],
    mutated: [],
    references: [],
  });
}

/**
 * Links a parsed program and indexes its symbols.
 *
 * @param text - Parsed text.
 * @param limit - Exclusive end of the part of `text` that came from the buffer.
 * @param result - Native parse result with a program.
 * @returns The linked tree.
 */
function syntaxTree(
  text: string,
  limit: number,
  result: {
    program?: string | null;
    symbols: number[];
    mutated: boolean[];
    references: number[];
  },
): SyntaxTree {
  const program = JSON.parse(result.program!) as Program;
  const symbols = new Map<number, number>();
  const declarations: (Node | undefined)[] = [];
  for (const [index, start] of result.symbols.entries()) {
    symbols.set(start, index);
    declarations.push(undefined);
  }
  for (let index = 0; index < result.references.length; index += 2) {
    symbols.set(result.references[index]!, result.references[index + 1]!);
  }
  const declaring = new Map(result.symbols.map((start, index) => [start, index]));
  const nodes: Node[] = [];
  const stack: Node[] = [program];
  while (stack.length > 0) {
    const node = stack.pop()!;
    nodes.push(node);
    if (node.type === "Identifier") {
      // An import specifier or a shorthand pattern repeats the name at the same start, and the
      // declaring identifier follows the other one.
      const symbol = declaring.get(node.start);
      if (symbol !== undefined) {
        declarations[symbol] = node;
      }
    }
    const children: Node[] = [];
    const record = node as unknown as Record<string, unknown>;
    for (const key in record) {
      if (key === "parent") {
        continue;
      }
      const value = record[key];
      if (Array.isArray(value)) {
        for (const [position, item] of value.entries()) {
          if (isNode(item)) {
            const child = lift(item);
            value[position] = child;
            children.push(child);
          }
        }
      } else if (isNode(value)) {
        const child = lift(value);
        record[key] = child;
        children.push(child);
      }
    }
    for (const child of children) {
      (child as { parent?: Node }).parent = node;
    }
    stack.push(...children.reverse());
  }
  return {
    text,
    limit,
    program,
    nodes,
    symbols,
    declarations,
    mutated: result.mutated,
  };
}

/**
 * Reports whether a parsed JSON value is an AST node.
 *
 * @param value - Field value of a node.
 * @returns Whether the value is an object with a string `type`.
 */
function isNode(value: unknown): value is Node {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { type?: unknown }).type === "string"
  );
}

/**
 * Replaces a `ChainExpression` with its element, which has the same range, so that optional
 * calls and accesses have the shape of ordinary calls and accesses.
 *
 * @param node - Child node.
 * @returns The chain element, or `node` itself.
 */
function lift(node: Node): Node {
  return node.type === "ChainExpression" ? node.expression : node;
}

/**
 * Lists the text that closes what `text` leaves open: a string, a comment, a regular
 * expression, template literals and their substitutions, and brackets.
 *
 * @param text - Start of a buffer. A string that a line break ends stays closed, and a closing
 * bracket without an opener is ignored.
 * @returns Text to append, innermost closer first.
 */
function closers(text: string): string {
  const open: string[] = [];
  let regex = true;
  let index = 0;
  /**
   * Appends the closers of the open templates and brackets.
   *
   * @param first - Text that closes the innermost token first.
   * @returns The complete suffix.
   */
  const close = (first = "") =>
    first +
    open
      .toReversed()
      .map((closer) => (closer === "${" ? "}" : closer))
      .join("");
  while (index < text.length) {
    const char = text[index]!;
    if (open.at(-1) === "`") {
      if (char === "\\") {
        index += 2;
      } else if (char === "`") {
        open.pop();
        index++;
        regex = false;
      } else if (char === "$" && text[index + 1] === "{") {
        open.push("${");
        index += 2;
        regex = true;
      } else {
        index++;
      }
      continue;
    }
    if (/\s/u.test(char)) {
      index++;
    } else if (char === "/" && text[index + 1] === "/") {
      const end = text.slice(index).search(/[\n\r\u2028\u2029]/u);
      if (end < 0) {
        return close("\n");
      }
      index += end;
    } else if (char === "/" && text[index + 1] === "*") {
      const end = text.indexOf("*/", index + 2);
      if (end < 0) {
        return close("*/");
      }
      index = end + 2;
    } else if (char === "'" || char === '"' || (char === "/" && regex)) {
      let end = index + 1;
      let inClass = false;
      for (; end < text.length; end++) {
        const next = text[end]!;
        if (next === "\\") {
          end++;
        } else if (/[\n\r\u2028\u2029]/u.test(next)) {
          break;
        } else if (char === "/" && next === "[") {
          inClass = true;
        } else if (char === "/" && next === "]") {
          inClass = false;
        } else if (next === char && !inClass) {
          break;
        }
      }
      if (end >= text.length) {
        return close(char);
      }
      index = end + 1;
      regex = false;
    } else if (char === "`") {
      open.push("`");
      index++;
    } else if (char === "(" || char === "[" || char === "{") {
      open.push(char === "(" ? ")" : char === "[" ? "]" : "}");
      index++;
      regex = true;
    } else if (char === ")" || char === "]" || char === "}") {
      if (char === "}" && open.at(-1) === "${") {
        open.pop();
      } else if (open.at(-1) === char) {
        open.pop();
      }
      index++;
      regex = false;
    } else if (/[\p{ID_Continue}$]/u.test(char)) {
      const word = /^[\p{ID_Continue}$\u200c\u200d]+/u.exec(text.slice(index))![0];
      index += word.length;
      regex = regexKeywords.has(word);
    } else {
      index++;
      regex = true;
    }
  }
  return close();
}

/** Keywords after which a slash starts a regular expression rather than a division. */
const regexKeywords = new Set([
  "await",
  "case",
  "delete",
  "do",
  "else",
  "in",
  "instanceof",
  "new",
  "of",
  "return",
  "throw",
  "typeof",
  "void",
  "yield",
]);

/**
 * Visits every node of a tree, parents before children.
 *
 * @param tree - Parsed tree.
 * @param visit - Callback for each node. It must not change the tree.
 */
export function walk(tree: SyntaxTree, visit: (node: Node) => void): void {
  for (const node of tree.nodes) {
    visit(node);
  }
}

/** A string literal or a template literal without substitutions. */
export type StringLike = StringLiteral | (TemplateLiteral & { expressions: [] });

/**
 * Recognizes a string literal or a template literal without substitutions.
 *
 * @param node - Node to test, or undefined.
 * @returns Whether the node has one static string value.
 */
export function isStringLike(node: Node | null | undefined): node is StringLike {
  return (
    !!node &&
    ((node.type === "Literal" && typeof node.value === "string") ||
      (node.type === "TemplateLiteral" && node.expressions.length === 0))
  );
}

/**
 * Returns the cooked value of a string-like node.
 *
 * @param node - String literal or template literal without substitutions.
 * @returns The value. A template with an invalid escape has the empty string.
 */
export function stringValue(node: StringLike): string {
  return node.type === "Literal" ? node.value : (node.quasis[0]!.value.cooked ?? "");
}

/**
 * Recognizes a property that assigns a value, such as `a: 1` or `"a": 1`. Shorthand
 * properties, methods, accessors, and spreads are excluded.
 *
 * @param node - Node to test.
 * @returns Whether the node is such a property.
 */
export function isPropertyAssignment(node: Node | null | undefined): node is ObjectProperty {
  return (
    node?.type === "Property" &&
    node.kind === "init" &&
    !node.method &&
    !node.shorthand &&
    node.parent?.type === "ObjectExpression"
  );
}

/**
 * Returns the written name of a property with a static key.
 *
 * @param property - Property whose key is not computed.
 * @returns The value of a string key, the name of an identifier key, or the spelling of
 * another literal key, such as `1.0`.
 */
export function propertyName(property: ObjectProperty): string {
  const key = property.key;
  if (isStringLike(key)) {
    return stringValue(key);
  }
  if (key.type === "Identifier") {
    return key.name;
  }
  return key.type === "Literal" ? (key.raw ?? String(key.value)) : "";
}

/** Expression types that only wrap another expression for the type checker or for grouping. */
const wrappers = new Set([
  "ParenthesizedExpression",
  "TSAsExpression",
  "TSSatisfiesExpression",
  "TSNonNullExpression",
]);

/**
 * Recognizes a parenthesized, `as`, `satisfies`, or non-null expression.
 *
 * @param node - Node to test.
 * @param nonNull - Whether a non-null assertion counts as a wrapper.
 * @returns Whether the node wraps the expression in its `expression` field.
 */
export function isWrapper(
  node: Node | null | undefined,
  nonNull = true,
): node is Node & { expression: Expression } {
  return !!node && wrappers.has(node.type) && (nonNull || node.type !== "TSNonNullExpression");
}

/**
 * Recognizes a non-computed member access with an identifier name, such as `a.b` or `a?.b`.
 *
 * @param node - Node to test.
 * @param name - Optional exact property name.
 * @returns Whether the node is such an access.
 */
export function isPropertyAccess(
  node: Node | null | undefined,
  name?: string,
): node is Node & { type: "MemberExpression"; object: Expression; property: { name: string } } {
  return (
    node?.type === "MemberExpression" &&
    !node.computed &&
    node.property.type === "Identifier" &&
    (name === undefined || node.property.name === name)
  );
}

/** A literal token: a string literal, or the text of a template between its delimiters. */
export interface LiteralToken {
  /** Inclusive start of the token, at its opening quote, backtick, or `}`. */
  start: number;
  /** Exclusive end of the token, after its closing quote or backtick, or after `${`. */
  end: number;
  /** Cooked value, or undefined for a template with an invalid escape. */
  text: string | undefined;
  /** Quote that encloses a string, or a backtick for template text. */
  quote: '"' | "'" | "`";
  /** Length of the delimiter that ends the token: 2 before a substitution, 1 otherwise. */
  closing: 1 | 2;
  /** True for template text after a substitution. */
  continued: boolean;
}

/**
 * Describes a string literal or one text part of a template literal as a token.
 *
 * @param tree - Tree that contains `node`.
 * @param node - String literal, template literal without substitutions, or template element.
 * @returns The token. Its end is cut at {@link SyntaxTree.limit} when the repair closed it.
 */
export function literalToken(tree: SyntaxTree, node: StringLike | TemplateElement): LiteralToken {
  if (node.type === "Literal") {
    return {
      start: node.start,
      end: node.end,
      text: node.value,
      quote: tree.text[node.start] === "'" ? "'" : '"',
      closing: 1,
      continued: false,
    };
  }
  const element = node.type === "TemplateLiteral" ? node.quasis[0]! : node;
  const template = element.parent as TemplateLiteral;
  return {
    start: element === template.quasis[0] ? template.start : element.start,
    end: element.tail ? template.end : element.end,
    text: element.value.cooked ?? undefined,
    quote: "`",
    closing: element.tail ? 1 : 2,
    continued: element !== template.quasis[0],
  };
}

/**
 * Returns the start of an argument or element with its leading trivia: the position after the
 * opening parenthesis or bracket, or after the comma that precedes it.
 *
 * @param tree - Tree that contains the container.
 * @param container - Call, array, or object whose elements are listed in `elements`.
 * @param elements - Arguments, elements, or properties of `container`. A hole is null.
 * @param index - Position of the element.
 * @returns UTF-16 offset in {@link SyntaxTree.text}.
 */
export function elementStart(
  tree: SyntaxTree,
  container: Node,
  elements: readonly (Node | null)[],
  index: number,
): number {
  let position: number;
  if (index === 0) {
    if (container.type !== "CallExpression") {
      return container.start + 1;
    }
    const call = container as CallExpression;
    position = skipTrivia(tree.text, (call.typeArguments ?? call.callee).end);
    if (tree.text.startsWith("?.", position)) {
      position = skipTrivia(tree.text, position + 2);
    }
    return position + 1;
  }
  let previous = index - 1;
  position = container.start + 1;
  for (; previous >= 0; previous--) {
    const node = elements[previous];
    if (node) {
      position = node.end;
      break;
    }
  }
  // Each hole after the previous element adds one comma.
  for (let comma = previous; comma < index; comma++) {
    position = skipTrivia(tree.text, position);
    if (tree.text[position] === ",") {
      position++;
    }
  }
  return position;
}

/**
 * Skips whitespace and comments.
 *
 * @param text - Parsed text.
 * @param position - Start offset.
 * @returns The offset of the next token, or the text length.
 */
function skipTrivia(text: string, position: number): number {
  const trivia = /\s+|\/\/[^\n\r\u2028\u2029]*|\/\*[\s\S]*?\*\//uy;
  for (;;) {
    trivia.lastIndex = position;
    const match = trivia.exec(text);
    if (!match) {
      return position;
    }
    position += match[0].length;
  }
}
