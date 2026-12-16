import { mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { expect, test } from "vite-plus/test";

import type { CliResult } from "../src/result.ts";
import { run } from "./run.ts";

test("check with stored results reports what an analysis without them reports", async () => {
  const root = await mkdtemp(path.resolve(import.meta.dirname, "../../host/.test-cli-cache-"));
  const cacheDirectory = path.join(root, "node_modules", ".cache", "stillwind");
  /**
   * Runs check with and without stored results.
   *
   * @returns The output of the run with stored results, after checking that the run without
   * them prints the same output and exit code.
   */
  const check = async () => {
    const cached = await run(root, ["check", "--format", "json"]);
    const uncached = await run(root, ["check", "--format", "json", "--no-cache"]);
    expect(cached.stdout, cached.stderr).toBe(uncached.stdout);
    expect(cached.code).toBe(uncached.code);
    const result = JSON.parse(cached.stdout) as CliResult;
    return {
      code: cached.code,
      codes: result.diagnostics.map(({ file, report }) => `${file} ${report.code}`),
    };
  };
  /** Reads the text of every cache file. */
  const cacheText = async () =>
    (
      await Promise.all(
        (await readdir(cacheDirectory)).map((name) =>
          readFile(path.join(cacheDirectory, name), "utf8"),
        ),
      )
    ).join("\n");
  try {
    await writeFile(
      path.join(root, "stillwind.config.ts"),
      'import {defineConfig} from "stillwind/config";export default defineConfig({projects:[{css:"root.css",files:["*.ts"]}]});',
    );
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @utility pad{padding:1px} @stillwind-slot utilities;",
    );
    await writeFile(
      path.join(root, "tokens.ts"),
      'import {style} from "stillwind/react"; export const token=style("pad");',
    );
    await writeFile(
      path.join(root, "entry.ts"),
      'import {style} from "stillwind/react"; import {token} from "./tokens"; export const value=style(token,"red");',
    );
    await writeFile(
      path.join(root, "other.ts"),
      'import {style} from "stillwind/react"; export const value=style("pad");',
    );

    expect(await check()).toEqual({ code: 0, codes: [] });
    expect(await cacheText()).toContain("other.ts");
    expect(await check()).toEqual({ code: 0, codes: [] });

    // Only the imported module changes, and the entry that reads it reports the error.
    await writeFile(path.join(root, "tokens.ts"), 'export const token: string = "pad";');
    expect(await check()).toEqual({ code: 1, codes: ["entry.ts invalid-style-input"] });

    // Only the stylesheet changes, and files whose text is unchanged report the error.
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @stillwind-slot utilities;",
    );
    expect((await check()).codes).toContain("other.ts unknown-utility");

    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @utility pad{padding:1px} @stillwind-slot utilities;",
    );
    await writeFile(
      path.join(root, "tokens.ts"),
      'import {style} from "stillwind/react"; export const token=style("pad");',
    );
    expect(await check()).toEqual({ code: 0, codes: [] });

    await rm(path.join(root, "other.ts"));
    expect(await check()).toEqual({ code: 0, codes: [] });
    expect(await cacheText()).not.toContain("other.ts");
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
