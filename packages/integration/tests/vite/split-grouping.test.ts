import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { stillwind } from "@stillwind/integration/vite";
import { build } from "vite";
import { expect, onTestFinished, test } from "vite-plus/test";

test("utility rules of producers that the same entries load share one stylesheet", async () => {
  const packageRoot = fileURLToPath(new URL("../../", import.meta.url));
  const root = mkdtempSync(path.join(packageRoot, ".test-split-grouping-"));
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const files = {
    "index.html": '<script type="module" src="/main.ts"></script>',
    "main.ts": `import { a } from './a.ts';
import { b } from './b.ts';
export const load = () => import('./route.ts');
console.log(a, b);
`,
    "a.ts": "import { style } from 'stillwind/react'; export const a = style('a');",
    "b.ts": "import { style } from 'stillwind/react'; export const b = style('b');",
    "route.ts": "import { style } from 'stillwind/react'; export const route = style('route');",
    "root.css":
      "@utility a { margin: 11px; } @utility b { margin: 12px; } @utility route { margin: 13px; } @layer utilities { @stillwind-slot utilities; }",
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
  const asset = (fileName: string) => {
    const item = result.output.find((output) => output.fileName === fileName);
    return item?.type === "asset" ? String(item.source) : "";
  };
  const manifest = JSON.parse(asset("stillwind-manifest.json")) as {
    parts: { id: string; href: string }[];
    modules: Record<string, string[]>;
  };
  const file = (margin: string) =>
    manifest.parts.filter((part) => asset(part.href.slice(1)).includes(margin));
  const entry = result.output.find((item) => item.type === "chunk" && item.isEntry);
  if (entry?.type !== "chunk") {
    expect.fail("Expected an entry chunk");
  }

  expect(file("11px")).toHaveLength(1);
  expect(file("12px")).toEqual(file("11px"));
  expect(file("13px")).toHaveLength(1);
  expect(file("13px")).not.toEqual(file("11px"));
  expect(manifest.modules["a.ts"]).toContain(file("11px")[0]!.id);
  expect(manifest.modules["b.ts"]).toContain(file("11px")[0]!.id);
  expect([...(entry.viteMetadata?.importedCss ?? [])]).not.toContain(
    file("13px")[0]!.href.slice(1),
  );
});
