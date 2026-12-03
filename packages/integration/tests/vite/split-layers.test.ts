import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { stillwind } from "@stillwind/integration/vite";
import { build } from "vite";
import { expect, onTestFinished, test } from "vite-plus/test";

test("split parts declare their bucket sublayers in manifest order before any part uses them", async () => {
  const output = await buildSplit(
    "@layer base, utilities; @utility red { color: red; } @utility blue { color: blue !important; margin: 0; } @layer utilities { @stillwind-slot utilities; }",
  );
  const asset = (fileName: string) => {
    const item = output.find((entry) => entry.fileName === fileName);
    if (item?.type !== "asset") {
      expect.fail(`Expected the asset ${fileName}`);
    }
    return String(item.source);
  };
  const manifest = JSON.parse(asset("stillwind-manifest.json")) as {
    parts: { href: string }[];
  };
  const parts = manifest.parts.map((part) => asset(part.href.slice(1)));
  const statement =
    /@layer utilities\{@layer ([\w,-]+);((?:@layer [\w-]+\{@layer [\w,]+;\})+)\}/.exec(parts[0]);
  if (!statement) {
    expect.fail("Expected the first part to declare the part layers");
  }
  const declared = Object.fromEntries(
    [...statement[2].matchAll(/@layer ([\w-]+)\{@layer ([\w,]+);\}/g)].map((m) => [
      m[1],
      m[2].split(","),
    ]),
  );
  const used = (bucket: string) => [
    ...new Set(
      parts
        .slice(1)
        .flatMap((css) => [...css.matchAll(/@layer ([\w-]+)\.(s\w+)\{/g)])
        .filter((m) => m[1] === bucket)
        .map((m) => m[2]),
    ),
  ];

  expect(statement[1].split(",")).toEqual(["n0-1-0", "i0-1-0"]);
  expect(used("n0-1-0")).toHaveLength(2);
  expect(declared["n0-1-0"]).toEqual(used("n0-1-0"));
  expect(declared["i0-1-0"]).toEqual(used("i0-1-0").reverse());
  expect(parts.join("")).toMatch(/@layer i0-1-0\.s\w+\{\.sw_\w+\{color:\s*blue\s*!important;?\}\}/);
});

test("split emission rejects a utilities slot outside a named cascade layer", async () => {
  await expect(
    buildSplit("@utility red { color: red; } @stillwind-slot utilities;"),
  ).rejects.toThrow(
    "split emission requires every `@stillwind-slot utilities;` inside one named cascade layer",
  );
});

/**
 * Builds an application whose entry and lazy route use different utilities with split emission.
 *
 * @param css - Root stylesheet of the project.
 * @returns The bundle output of the client build.
 */
async function buildSplit(css: string) {
  const packageRoot = fileURLToPath(new URL("../../", import.meta.url));
  const root = mkdtempSync(path.join(packageRoot, ".test-split-layers-"));
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const files = {
    "index.html": '<script type="module" src="/main.ts"></script>',
    "main.ts": `
import { style } from 'stillwind/react';
console.log(style('red'));
void import('./route.ts');
`,
    "route.ts": "import { style } from 'stillwind/react'; console.log(style('blue'));",
    "root.css": css,
  };
  for (const [filename, content] of Object.entries(files)) {
    const file = path.join(root, filename);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, content);
  }
  const result = await build({
    configFile: false,
    root,
    logLevel: "silent",
    plugins: [
      stillwind({ configFile: false, css: path.join(root, "root.css"), emission: "split" }),
    ],
    build: { write: false, minify: false, cssMinify: false, modulePreload: false },
  });
  if (Array.isArray(result) || !("output" in result)) {
    expect.fail("Expected one completed build");
  }
  return result.output;
}
