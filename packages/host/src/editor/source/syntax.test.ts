import { expect, test } from "vite-plus/test";

import { elementStart, parseSyntax, walk } from "./syntax.ts";

const tsx = { language: "tsx", moduleKind: "module" } as const;

test("incomplete input at the end keeps the syntax before the cursor", () => {
  const text = 'import {style} from "stillwind/react"; const card=style({"hover:":"bg-br';
  const tree = parseSyntax(text, tsx);
  expect(tree.limit).toBe(text.length);
  const values: string[] = [];
  walk(tree, (node) => {
    if (node.type === "Literal" && typeof node.value === "string") {
      values.push(node.value);
    }
  });
  expect(values).toEqual(["stillwind/react", "hover:", "bg-br"]);
});

test("a fatal error in the middle drops the text after the error's line", () => {
  const text = 'const a = f("x\nconst b = 1;\n';
  const tree = parseSyntax(text, tsx);
  expect(tree.limit).toBe(text.indexOf("\n"));
  expect(tree.program.body).toHaveLength(1);
});

test("identifiers resolve to their declarations and optional chains are unwrapped", () => {
  const text = "let a = 1; a++; const b = a?.c(a);";
  const tree = parseSyntax(text, tsx);
  const references = tree.nodes.filter(
    (node) => node.type === "Identifier" && node.name === "a" && node.start > 4,
  );
  expect(references.map((node) => tree.symbols.get(node.start))).toEqual([0, 0, 0]);
  expect(tree.declarations[0]?.parent?.type).toBe("VariableDeclarator");
  expect(tree.mutated).toEqual([true, false]);
  expect(tree.nodes.some((node) => node.type === "ChainExpression")).toBe(false);
});

test("element starts follow the opening delimiter or the preceding comma", () => {
  const text = "f /* ( */ ( a /* , */ , b); [x, , y];";
  const tree = parseSyntax(text, tsx);
  const call = tree.nodes.find((node) => node.type === "CallExpression")!;
  const array = tree.nodes.find((node) => node.type === "ArrayExpression")!;
  if (call.type !== "CallExpression" || array.type !== "ArrayExpression") {
    expect.fail("unexpected node types");
  }
  expect(elementStart(tree, call, call.arguments, 0)).toBe(text.indexOf("( a") + 1);
  expect(elementStart(tree, call, call.arguments, 1)).toBe(text.indexOf(", b") + 1);
  expect(elementStart(tree, array, array.elements, 2)).toBe(text.indexOf(", y") + 1);
});
