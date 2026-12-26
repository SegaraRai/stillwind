import { mkdtemp, readdir, readFile, rm, utimes, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";

import { rspack } from "@rspack/core";
import { StillwindPlugin } from "@stillwind/integration/webpack";
import { expect, onTestFinished, test } from "vite-plus/test";
import webpack from "webpack";

for (const backend of ["webpack", "rspack"] as const) {
  test(`${backend} watch reevaluates imported configuration after each rebuild`, async () => {
    const { root, watch } = await compilerFixture(backend, "config");
    await writeFile(
      path.join(root, "stillwind.config.ts"),
      'import css from "./settings.ts"; export default {projects:[{css,files:["*.js"],automatic:false}]};',
    );
    await writeFile(
      path.join(root, "blue.css"),
      "@utility red{color:blue}@stillwind-slot utilities;",
    );
    const settings = path.join(root, "settings.ts");
    await writeFile(settings, 'export default "root.css";');
    const nextBuild = watch();
    for (const [index, color] of ["red", "blue", "red"].entries()) {
      if (index > 0) {
        await writeFile(settings, `export default "${color === "blue" ? "blue" : "root"}.css";`);
      }
      await nextBuild();
      const global: { css?: string } = {};
      runInNewContext(await readFile(path.join(root, "dist/main.js"), "utf8"), {
        globalThis: global,
        self: {},
      });
      expect(global.css).toMatch(new RegExp(`color:\\s*${color}`));
    }
  });

  test(`${backend} watch compiles a producer with the current types of an edited import`, async () => {
    const { root, watch } = await compilerFixture(backend, "plugin");
    // Scripts receive type facts only in TypeScript files. The helper has no Stillwind import, so
    // only the checker reads its type.
    await writeFile(path.join(root, "main.js"), "import './app.ts';");
    await writeFile(
      path.join(root, "app.ts"),
      "import {style} from 'stillwind/react';import {keep} from './keep.ts';const base=style.ref('base');const token=keep(base);globalThis.props=style({[token('')]:'red'});",
    );
    const keep = path.join(root, "keep.ts");
    await writeFile(keep, "export const keep=structuredClone;");
    // The watcher reports files written shortly before it starts as changed in its second build.
    const past = new Date(Date.now() - 60_000);
    for (const file of await readdir(root)) {
      await utimes(path.join(root, file), past, past);
    }
    const nextBuild = watch();
    await nextBuild();
    await writeFile(keep, "export const keep=JSON.parse;");
    await nextBuild(true);
  });

  test(`${backend} skips denied lint findings in scripts and stylesheets while rejecting compiler errors`, async () => {
    const { root, build } = await compilerFixture(backend, "config");
    await writeFile(
      path.join(root, "stillwind.config.ts"),
      'export default {projects:[{css:"root.css",files:["*.js"],automatic:false,lint:{rules:{"unknown-utility":"deny"}}}]};',
    );
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red}@utility blue{color:blue}@stillwind-slot utilities;.card{@apply missing;}",
    );
    await writeFile(
      path.join(root, "main.js"),
      "import css from 'stillwind/module-css';import {style} from 'stillwind/react';globalThis.css=css;globalThis.props=style('red bogus');",
    );
    await build();
    const global: { css?: string } = {};
    runInNewContext(await readFile(path.join(root, "dist/main.js"), "utf8"), {
      globalThis: global,
      self: {},
    });
    expect(global.css).toMatch(/color:\s*red/);
    await writeFile(path.join(root, "root.css"), "@theme {");
    await expect(build()).rejects.toThrow();
  });

  test(`${backend} reads an async project configuration with StillwindPlugin`, async () => {
    const { root, build } = await compilerFixture(backend, "config");
    await writeFile(
      path.join(root, "stillwind.config.ts"),
      `
      import { defineConfig } from "stillwind/config";
      export default defineConfig(async () => ({
        projects: [{
          css: "root.css",
          files: ["*.js"],
          automatic: false,
        }]
      }));
    `,
    );
    await build();
    const global: { css?: string } = {};
    runInNewContext(await readFile(path.join(root, "dist/main.js"), "utf8"), {
      globalThis: global,
      self: {},
    });
    expect(global.css).toMatch(/color:\s*red/);
  });

  test(`${backend} rejects ambiguous project selection before compiling`, async () => {
    const { root, build } = await compilerFixture(backend, "config");
    await writeFile(
      path.join(root, "stillwind.config.ts"),
      'export default { projects: [{ css: "root.css", files: ["*.js"] }, { css: "root.css", files: ["*.ts"] }] }',
    );
    await expect(build()).rejects.toThrow("Cannot select one Stillwind project");
  });

  test(`${backend} supplies explicit CSS values with automatic output disabled in the plugin`, async () => {
    const { root, build } = await compilerFixture(backend, "plugin");
    await build();
    const files = await readdir(path.join(root, "dist"));
    expect(files.filter((file) => file.endsWith(".css"))).toEqual([]);
    const global: {
      css?: string;
      automatic?: unknown;
    } = {};
    runInNewContext(await readFile(path.join(root, "dist/main.js"), "utf8"), {
      globalThis: global,
      self: {},
    });
    expect(global.automatic).toBeDefined();
    expect(global.css).toMatch(/color:\s*red/);
    expect(global.css).not.toMatch(/color:\s*blue/);
  });
}

test("the internal loader supplies explicit CSS values without a plugin", async () => {
  const { root, build } = await compilerFixture("webpack", "explicit-loader");
  await build();
  const global: { css?: string } = {};
  runInNewContext(await readFile(path.join(root, "dist/main.js"), "utf8"), {
    globalThis: global,
    self: {},
  });
  expect(global.css).toMatch(/color:\s*red/);
  expect(global.css).not.toMatch(/color:\s*blue/);
});

test("automatic output through the internal loader requires the compilation plugin", async () => {
  const { build } = await compilerFixture("webpack", "automatic-loader");
  await expect(build()).rejects.toThrow(/requires new StillwindPlugin\(config\)/);
});

async function compilerFixture(
  backend: "webpack" | "rspack",
  transport: "plugin" | "explicit-loader" | "automatic-loader" | "config",
) {
  const root = await mkdtemp(fileURLToPath(new URL("../../.test-configuration-", import.meta.url)));
  const config = {
    configFile: false as const,
    css: "root.css",
    automatic: transport === "automatic-loader",
  };
  const factory = backend === "webpack" ? webpack : (rspack as unknown as typeof webpack);
  const compiler = factory({
    context: root,
    mode: "production",
    target: "web",
    entry: "./main.js",
    output: {
      path: path.join(root, "dist"),
      filename: "main.js",
    },
    optimization: {
      minimize: false,
    },
    experiments: {
      css: true,
    },
    plugins:
      transport === "plugin"
        ? [new StillwindPlugin(config)]
        : transport === "config"
          ? [new StillwindPlugin()]
          : [],
    module: {
      rules:
        transport === "plugin" || transport === "config"
          ? []
          : [
              {
                test: /\.js$/,
                use: [
                  {
                    loader: fileURLToPath(
                      import.meta.resolve("@stillwind/integration/internal/webpack-loader"),
                    ),
                    options: config,
                  },
                ],
              },
            ],
    },
  });
  onTestFinished(async () => {
    try {
      await new Promise<void>((resolve, reject) =>
        compiler.close((error) => (error ? reject(error) : resolve())),
      );
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });
  await Promise.all([
    writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red}@utility blue{color:blue}@stillwind-slot utilities;",
    ),
    writeFile(
      path.join(root, "main.js"),
      "import css from 'stillwind/module-css';import {style} from 'stillwind/react';import './automatic.js';globalThis.css=css;globalThis.props=style('red');",
    ),
    writeFile(
      path.join(root, "automatic.js"),
      "import {style} from 'stillwind/react';globalThis.automatic=style('blue');",
    ),
  ]);
  return {
    root,
    watch: () => {
      type Result = {
        error: Error | null;
        stats?: webpack.Stats | undefined;
      };
      const results: Result[] = [];
      let waiting: ((result: Result) => void) | undefined;
      compiler.watch({ aggregateTimeout: 20 }, (error, stats) => {
        const result = {
          error,
          stats,
        };
        if (waiting) {
          const notify = waiting;
          waiting = undefined;
          notify(result);
        } else {
          results.push(result);
        }
      });
      return async (failure = false) => {
        const result =
          results.shift() ??
          (await new Promise<Result>((resolve) => {
            waiting = resolve;
          }));
        expect(result.error).toBeNull();
        expect(result.stats?.hasErrors(), result.stats?.toString()).toBe(failure);
      };
    },
    build: () =>
      new Promise<void>((resolve, reject) =>
        compiler.run((error, stats) => {
          if (error || !stats || stats.hasErrors()) {
            reject(
              error ??
                new Error(
                  stats?.toString({
                    all: false,
                    errors: true,
                    errorDetails: true,
                  }),
                ),
            );
          } else {
            resolve();
          }
        }),
      ),
  };
}
