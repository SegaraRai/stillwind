import { mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { stillwind } from "@stillwind/integration/vite";
import { createBuilder } from "vite";
import { expect, onTestFinished, test } from "vite-plus/test";

/**
 * Builds an application with a client and an SSR environment in the given order and loads the
 * manifest that the server code reads.
 *
 * The client renders `client.ts`. The server renders `client.ts` and the server-only producer
 * `server.ts`, and exports the manifest from `virtual:stillwind/manifest`.
 *
 * @param order - Environment names in build order.
 * @returns Output files of both environments, warnings, and the manifest of the server module.
 */
async function buildApplication(order: readonly ("client" | "ssr")[]) {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-shared-manifest-"));
  onTestFinished(() => rm(root, { recursive: true, force: true }));
  const files = {
    "root.css": `@utility client { margin: 11px; }
@utility server { margin: 22px; }
@layer utilities { @stillwind-slot utilities; }`,
    "client.ts":
      "import { style } from 'stillwind/vanilla'; export const client = style('client');",
    "server.ts":
      "import { style } from 'stillwind/vanilla'; export const server = style('server');",
    "entry-client.ts": "import { client } from './client.ts'; console.log(client);",
    "entry-server.ts": `import manifest from 'virtual:stillwind/manifest';
import { client } from './client.ts';
import { server } from './server.ts';
export { client, manifest, server };`,
  };
  for (const [file, content] of Object.entries(files)) {
    await writeFile(path.join(root, file), content);
  }
  const warnings: string[] = [];
  const builder = await createBuilder({
    configFile: false,
    root,
    logLevel: "silent",
    customLogger: {
      info() {},
      warn(message) {
        warnings.push(message);
      },
      warnOnce(message) {
        warnings.push(message);
      },
      error() {},
      clearScreen() {},
      hasErrorLogged: () => false,
      hasWarned: false,
    },
    plugins: [
      stillwind({ configFile: false, css: path.join(root, "root.css"), emission: "split" }),
    ],
    environments: {
      client: {
        build: {
          outDir: "dist/client",
          rollupOptions: { input: path.join(root, "entry-client.ts") },
        },
      },
      ssr: {
        build: {
          outDir: "dist/server",
          ssr: path.join(root, "entry-server.ts"),
        },
      },
    },
    builder: {
      async buildApp(builder) {
        for (const name of order) {
          await builder.build(builder.environments[name]);
        }
      },
    },
  });
  await builder.buildApp();
  const list = async (directory: string) =>
    (await readdir(path.join(root, directory), { recursive: true })).map((file) =>
      String(file).replaceAll("\\", "/"),
    );
  const server = (await list("dist/server")).find((file) => file.endsWith(".js"))!;
  const module = (await import(pathToFileURL(path.join(root, "dist/server", server)).href)) as {
    manifest?: { revision: string; modules: Record<string, string[]> };
  };
  const clientManifest = JSON.parse(
    await readFile(path.join(root, "dist/client/stillwind-manifest.json"), "utf8"),
  ) as { revision: string };
  return {
    client: await list("dist/client"),
    server: await list("dist/server"),
    clientManifest,
    manifest: module.manifest,
    warnings,
  };
}

test("a server built before the client reads the client manifest, which covers server producers", async () => {
  const result = await buildApplication(["ssr", "client"]);

  expect(result.manifest?.revision).toBe(result.clientManifest.revision);
  expect(Object.keys(result.manifest?.modules ?? {}).toSorted()).toEqual([
    "client.ts",
    "server.ts",
  ]);
  expect(result.server.filter((file) => /\.css$|stillwind-manifest/.test(file))).toEqual([]);
  expect(result.warnings).toEqual([]);
});

test("a server built after the client reads the client manifest and reports producers that it lacks", async () => {
  const result = await buildApplication(["client", "ssr"]);

  expect(result.manifest?.revision).toBe(result.clientManifest.revision);
  expect(Object.keys(result.manifest?.modules ?? {})).toEqual(["client.ts"]);
  expect(result.server.filter((file) => /\.css$|stillwind-manifest/.test(file))).toEqual([]);
  expect(result.warnings.join("\n")).toContain("server.ts");
});
