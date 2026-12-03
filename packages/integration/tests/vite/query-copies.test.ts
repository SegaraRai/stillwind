import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { stillwind } from "@stillwind/integration/vite";
import { build, type Plugin } from "vite";
import { expect, onTestFinished, test } from "vite-plus/test";

test("a route split copy shares the classes and projections of its module and takes the rules that move into it", async () => {
  const packageRoot = fileURLToPath(new URL("../../", import.meta.url));
  const root = mkdtempSync(path.join(packageRoot, ".test-query-copies-"));
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const files = {
    "index.html": '<script type="module" src="/main.ts"></script>',
    "main.ts": "import { load } from './route.ts'; void load();",
    "route.ts": `import { style } from 'stillwind/react';
import './server.ts?stillwind.css';
export const route = style('route');
export const load = () => import('./route.ts?tsr-split=component');
`,
    "server.ts": "import { style } from 'stillwind/react'; export const server = style('server');",
    "root.css":
      "@utility route { margin: 31px; } @utility server { margin: 41px; } @layer utilities { @stillwind-slot utilities; }",
  };
  for (const [filename, content] of Object.entries(files)) {
    const file = path.join(root, filename);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, content);
  }
  // Moves the module body to its `?tsr-split=component` copy after Stillwind compiles both, as route code
  // splitting moves a route component. The original keeps its imports and the loader.
  const splitter: Plugin = {
    name: "test:splitter",
    enforce: "pre",
    transform(code, id) {
      if (id.endsWith("route.ts")) {
        const imports = code.split("\n").filter((line) => line.startsWith("import "));
        return [
          ...imports,
          "export const load = () => import('./route.ts?tsr-split=component');",
        ].join("\n");
      }
      return undefined;
    },
  };
  const result = await build({
    configFile: false,
    root,
    logLevel: "silent",
    plugins: [
      stillwind({ configFile: false, css: path.join(root, "root.css"), emission: "split" }),
      splitter,
    ],
    build: { write: false, minify: false, cssMinify: false, modulePreload: false },
  });
  if (Array.isArray(result) || !("output" in result)) {
    expect.fail("Expected one completed build");
  }
  const chunks = result.output.filter((item) => item.type === "chunk");
  const entry = chunks.find((chunk) => chunk.isEntry);
  const copy = chunks.find((chunk) =>
    chunk.facadeModuleId?.endsWith("route.ts?tsr-split=component"),
  );
  if (!entry || !copy) {
    expect.fail("Expected an entry chunk and a chunk for the copy");
  }
  const asset = (fileName: string) => {
    const item = result.output.find((output) => output.fileName === fileName);
    return item?.type === "asset" ? String(item.source) : "";
  };
  const manifest = JSON.parse(asset("stillwind-manifest.json")) as {
    parts: { href: string }[];
    modules: Record<string, string[]>;
  };
  const classes = manifest.parts.flatMap((part) =>
    [...asset(part.href.slice(1)).matchAll(/\.(sw_\w+)\s*\{[^}]*31px/g)].map((match) => match[1]),
  );
  const routeCss = [...(copy.viteMetadata?.importedCss ?? [])].filter((file) =>
    asset(file).includes("31px"),
  );

  expect(Object.keys(manifest.modules).toSorted()).toEqual(["route.ts", "server.ts"]);
  expect(classes).toHaveLength(1);
  expect(copy.code).toContain(classes[0]);
  expect(routeCss).toHaveLength(1);
  expect(manifest.parts.some((part) => asset(part.href.slice(1)).includes("41px"))).toBe(true);
  expect([...(entry.viteMetadata?.importedCss ?? [])]).not.toContain(routeCss[0]);
});
