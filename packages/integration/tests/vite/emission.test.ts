import { expect, test } from "vite-plus/test";

import { packStylesheet, partitionStylesheet } from "../../src/vite/emission.ts";

const part = (css: string, producers: string[], layered = false) => ({
  css,
  producers,
  layered,
  banners: [],
  key: css,
  slot: 0,
  sequence: 0,
  sourceMap: {
    sources: [
      {
        sourceMapSource: "input.css",
        content: css,
      },
    ],
    entries: [
      {
        source: 0,
        generatedStart: 0,
        generatedEnd: Buffer.byteLength(css),
        originalStart: 0,
        originalEnd: Buffer.byteLength(css),
        exact: true,
      },
    ],
  },
});

test("partitions retain red-blue-red occurrences and shift UTF-8 source coordinates", () => {
  const parts = [
    part(".é{color:red}", ["a"]),
    part(".b{padding:0}", ["a"]),
    part(".x{color:blue}", ["b"]),
    part(".é{color:red}", ["a"]),
  ];
  const output = partitionStylesheet(parts);
  expect(output.length).toBe(3);
  expect(output.map((part) => part.css).join("")).toBe(parts.map((part) => part.css).join(""));
  expect(output[0]!.sourceMap.entries[1]!.generatedStart).toBe(Buffer.byteLength(parts[0]!.css));
  expect(output[0]!.sourceMap.entries[1]!.source).toBe(1);
  expect(parts[0]!.sourceMap.entries.length).toBe(1);
});

test("packing joins shared support around layered occurrences and groups layered occurrences that load together", () => {
  const parts = [
    part("@layer s;", []),
    part(".a{color:red}", ["a"], true),
    part(".c{color:gray}", ["c"], true),
    part(".b{color:green}", ["b"], true),
    part(".d{color:white}", ["d"], true),
    part("@layer p{}", []),
    part(".x{color:blue}", ["x"]),
  ];
  const signatures = [undefined, "root", "route", "root", undefined, undefined, "root"];
  const output = packStylesheet(parts, (index) => signatures[index]);

  expect(output.parts.map((part) => part.css)).toEqual([
    "@layer s;@layer p{}",
    ".x{color:blue}",
    ".a{color:red}.b{color:green}",
    ".c{color:gray}",
    ".d{color:white}",
  ]);
  expect(output.positions).toEqual([0, 2, 3, 2, 4, 0, 1]);
  expect(output.parts[2]!.producers).toEqual(["a", "b"]);
  expect(output.parts[2]!.sourceMap.entries[1]!.generatedStart).toBe(
    Buffer.byteLength(".a{color:red}"),
  );
});
