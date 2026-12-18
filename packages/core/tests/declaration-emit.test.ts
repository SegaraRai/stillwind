import { execFile } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import { promisify } from "node:util";

import { expect, test } from "vite-plus/test";

const tsc = path.join(
  path.dirname(createRequire(import.meta.url).resolve("typescript/package.json")),
  "bin/tsc",
);

const frameworks = [
  "alpine",
  "astro",
  "lit",
  "preact",
  "qwik",
  "react",
  "solid",
  "svelte",
  "vanilla",
  "vue",
] as const;

test("declaration emit names exported style() results through the framework entrypoint", async () => {
  // The directory stays inside the package so that `stillwind/*` resolves to the packed
  // entrypoints through package self-reference.
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-declaration-emit-"));
  try {
    const files = await Promise.all(
      frameworks.map(async (framework) => {
        const file = path.join(root, `${framework}.ts`);
        await writeFile(
          file,
          [
            `import { style } from "stillwind/${framework}";`,
            `export const base = style("p-2");`,
            `export const composed = style(base, "text-sm");`,
            "",
          ].join("\n"),
        );
        return [framework, file] as const;
      }),
    );
    const outDir = path.join(root, "out");
    await writeFile(
      path.join(root, "tsconfig.json"),
      JSON.stringify({
        compilerOptions: {
          declaration: true,
          emitDeclarationOnly: true,
          module: "nodenext",
          moduleResolution: "nodenext",
          outDir,
          rootDir: root,
          skipLibCheck: true,
          strict: true,
          target: "es2024",
          types: [],
        },
        files: files.map(([, file]) => file),
      }),
    );
    const result = await promisify(execFile)(
      process.execPath,
      [tsc, "--project", root, "--pretty", "false"],
      { cwd: root },
    ).catch((error: { stdout?: string; message: string }) => ({
      stdout: error.stdout || error.message,
    }));
    expect(result.stdout).toBe("");

    for (const [framework, file] of files) {
      const declaration = await readFile(
        path.join(outDir, `${path.basename(file, ".ts")}.d.ts`),
        "utf8",
      );
      for (const name of ["base", "composed"]) {
        expect(declaration).toMatch(
          new RegExp(`const ${name}: import\\("stillwind/${framework}"[^)]*\\)\\.StyleResultOf<`),
        );
      }
    }
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
