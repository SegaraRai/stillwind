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

test("leading array holes keep trivia before the first element", () => {
  const text = "[, , /* c */ 'a'];";
  const tree = parseSyntax(text, tsx);
  const array = tree.nodes.find((node) => node.type === "ArrayExpression")!;
  if (array.type !== "ArrayExpression") {
    expect.fail("expected ArrayExpression");
  }
  expect(elementStart(tree, array, array.elements, 2)).toBe(text.indexOf("/* c */") - 1);
});

test("JSX closing tags and text quotes do not break error recovery", () => {
  const text = "const x = <p>Don't</p>; const y = style(\"bg-";
  const tree = parseSyntax(text, tsx);
  expect(tree.limit).toBe(text.length);
  const values: string[] = [];
  walk(tree, (node) => {
    if (node.type === "Literal" && typeof node.value === "string") {
      values.push(node.value);
    }
  });
  expect(values).toContain("bg-");
});

test("incomplete object property keys parse so variant completion can index them", () => {
  for (const text of ['const c = style({ "ho', 'const c = style({ "ho"']) {
    const tree = parseSyntax(text, tsx);
    expect(tree.limit).toBe(text.length);
    const prop = tree.nodes.find((node) => node.type === "Property");
    expect(prop?.type).toBe("Property");
    if (prop?.type === "Property" && prop.key.type === "Literal") {
      expect(prop.key.value).toBe("ho");
    } else {
      expect.fail("expected string literal property key");
    }
  }
});

test("trailing backslashes and CRLF line continuations recover cleanly", () => {
  const trailing = 'const a = style("p-4\\';
  expect(parseSyntax(trailing, tsx).limit).toBe(trailing.length);

  const trailingTemplate = "const a = style(`p-4\\";
  expect(parseSyntax(trailingTemplate, tsx).limit).toBe(trailingTemplate.length);

  const crlf = 'const a = "x\\\r\ny"; const b = style("bg-';
  const tree = parseSyntax(crlf, tsx);
  expect(tree.limit).toBe(crlf.length);
  const values: string[] = [];
  walk(tree, (node) => {
    if (node.type === "Literal" && typeof node.value === "string") {
      values.push(node.value);
    }
  });
  expect(values).toContain("bg-");
});

test("merged type and value declarations bind references to the value declaration", () => {
  const text = 'type Foo = string; const Foo = style("p-4"); const x = Foo;';
  const tree = parseSyntax(text, tsx);
  const valueStart = text.indexOf("const Foo") + "const ".length;
  const refStart = text.lastIndexOf("Foo");
  const symbol = tree.symbols.get(refStart);
  expect(symbol).toBeDefined();
  expect(tree.symbols.get(valueStart)).toBe(symbol);
  expect(tree.declarations[symbol!]?.parent?.type).toBe("VariableDeclarator");
});
