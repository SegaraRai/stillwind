import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { expect, test } from "vite-plus/test";

import { createFileSystemAnalysisHost } from "../filesystem.ts";
import { AnalysisProject, type AnalysisResult } from "./project.ts";

test("stored results are reused until the stylesheet or an imported source changes", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-cache-"));
  const css = path.join(root, "root.css");
  const tokens = path.join(root, "tokens.ts");
  const entry = path.join(root, "entry.ts");
  const other = path.join(root, "other.ts");
  const files = [tokens, entry, other];
  const cache = { file: path.join(root, "cache", "analysis.json"), key: "test" };
  const open = () =>
    new AnalysisProject(
      createFileSystemAnalysisHost({ css: "root.css", files: ["*.ts"], tsconfig: false }, root),
    );
  /**
   * Analyzes the files with a new project, with or without the cache.
   *
   * @returns The reports and statuses of the files, and whether the checker started.
   */
  const analyze = async (cached: boolean) => {
    const project = open();
    try {
      const results = await project.analyzeAll(files, cached ? { cache } : {});
      return {
        results: results.map(({ status, reports }: AnalysisResult) => ({ status, reports })),
        checked: project.checkerStats !== undefined,
      };
    } finally {
      await project.close();
    }
  };
  try {
    await writeFile(
      css,
      "@utility red{color:red} @utility blue{color:blue} @stillwind-slot utilities;",
    );
    await writeFile(
      tokens,
      'import {style} from "stillwind/react"; export const token=style("red");',
    );
    await writeFile(
      entry,
      'import {style} from "stillwind/react"; import {token} from "./tokens"; export const value=style(token,"blue");',
    );
    await writeFile(
      other,
      'import {style} from "stillwind/react"; export const value=style("blue");',
    );

    const first = await analyze(true);
    const reused = await analyze(true);
    expect(reused.results).toEqual(first.results);
    expect(reused.checked).toBe(false);

    await writeFile(
      tokens,
      'import {style} from "stillwind/react"; export const token=style("missing-utility");',
    );
    const imported = await analyze(true);
    expect(imported.results).toEqual((await analyze(false)).results);
    expect(imported.results[1].reports).not.toEqual(first.results[1].reports);

    await writeFile(css, "@utility red{color:red} @stillwind-slot utilities;");
    const restyled = await analyze(true);
    expect(restyled.results).toEqual((await analyze(false)).results);
    expect(restyled.results[2].reports).not.toEqual(imported.results[2].reports);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});

test("an entry is reused when a dependency imports a component from a package", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-cache-"));
  const entry = path.join(root, "entry.ts");
  const files = new Map([
    ["root.css", "@utility red{color:red} @stillwind-slot utilities;"],
    ["node_modules/kit/package.json", '{"name":"kit","exports":"./index.ts"}'],
    ["node_modules/kit/index.ts", 'export {default as Code} from "./Code.svelte";'],
    ["node_modules/kit/Code.svelte", "<p>code</p>"],
    [
      "entry.ts",
      'import {style} from "stillwind/svelte"; import {Code} from "kit"; export const value=style("red"); export const code=Code;',
    ],
  ]);
  const cache = {
    file: path.join(root, "cache", "analysis.json"),
    key: "test",
  };
  const checked = async () => {
    const project = new AnalysisProject(
      createFileSystemAnalysisHost(
        {
          css: "root.css",
          files: ["*.ts"],
          tsconfig: false,
        },
        root,
      ),
    );
    try {
      await project.analyzeAll([entry], {
        cache,
      });
      return project.checkerStats !== undefined;
    } finally {
      await project.close();
    }
  };
  try {
    for (const [name, text] of files) {
      await mkdir(path.dirname(path.join(root, name)), { recursive: true });
      await writeFile(path.join(root, name), text);
    }
    expect(await checked()).toBe(true);
    expect(await checked()).toBe(false);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
