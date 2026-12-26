import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { fingerprint } from "@stillwind/native";
import { expect, test } from "vite-plus/test";

import { discoverNodeWorkspace, openNodeWorkspaces } from "../dist/node.js";

test("a folder without a configuration opens nothing until a document selects a package", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "stillwind-node-discovery-"));
  const context = {
    workspaceFolders: [pathToFileURL(root).href],
  };
  const app = path.join(root, "apps/web");
  const config = path.join(app, "stillwind.config.ts");
  const uri = pathToFileURL(path.join(app, "App.tsx")).href;
  let discovered: Awaited<ReturnType<typeof discoverNodeWorkspace>>;
  try {
    await mkdir(app, { recursive: true });
    await writeFile(config, 'export default {projects:[{css:"theme.css",files:["*.tsx"]}]}');
    await writeFile(path.join(app, "theme.css"), "@theme { --color-brand:red; }");

    const opened = await openNodeWorkspaces(context);
    expect([...opened.workspaces.keys()]).toEqual([]);
    expect([...(opened.errors ?? [])]).toEqual([]);

    expect(await discoverNodeWorkspace(uri, context, new Set([config]))).toBeUndefined();
    discovered = await discoverNodeWorkspace(uri, context, new Set());
    expect([...(discovered?.workspaces.keys() ?? [])]).toEqual([config]);
  } finally {
    for (const workspace of discovered?.workspaces.values() ?? []) {
      await workspace.close();
    }
    await rm(root, { recursive: true, force: true });
  }
});

test("Node workers answer editor queries from unsaved source and stylesheet buffers", async () => {
  const root = await mkdtemp(path.resolve(import.meta.dirname, "../../host/.test-node-editor-"));
  const entry = path.join(root, "entry.tsx");
  const uri = pathToFileURL(entry).href;
  const cssUri = pathToFileURL(path.join(root, "theme.css")).href;
  const source =
    'import {style} from "stillwind/react"; export const card=style("p-[16px] bg-brand");';
  const css = `@stillwind-theme-namespace --spacing-* [length] scale;
@theme { --spacing:.25rem; --color-brand:red; }
@utility p-* { padding:--value(--spacing(), [length]); }
@utility bg-* { background-color:--value(--color-*, [color]); }
@variant hover { &:hover { @slot; } } @stillwind-slot utilities;`;
  let opened: Awaited<ReturnType<typeof openNodeWorkspaces>> | undefined;
  try {
    await writeFile(
      path.join(root, "stillwind.config.ts"),
      'export default {projects:[{css:"theme.css",files:["*.tsx"]}]}',
    );
    await writeFile(path.join(root, "theme.css"), css);
    await writeFile(entry, 'import {style} from "stillwind/react"; const card=style("bg-brand");');
    opened = await openNodeWorkspaces({ workspaceFolders: [pathToFileURL(root).href] });
    expect([...(opened.errors ?? [])]).toEqual([]);
    const workspace = [...opened.workspaces.values()][0];
    await workspace.update(uri, source, 1);
    const fixes = await workspace.query!(uri, { kind: "fixes" });
    expect(fixes[0].result).toMatchObject({
      revision: fingerprint(source),
      edits: [{ newText: "p-4" }],
    });
    const hover = await workspace.query!(uri, { kind: "hover", offset: source.indexOf("card") });
    expect(hover[0].result.hover?.css).toContain("&");
    expect(hover[0].result.hover?.css).toContain("padding");
    const completions = await workspace.query!(uri, {
      kind: "completion",
      offset: source.indexOf("bg-brand"),
    });
    expect(completions[0].result.completions?.some((item) => item.label === "hover:")).toBe(true);
    await workspace.update(cssUri, css.replace("--color-brand:red", "--color-brand:blue"), 1);
    const colors = await workspace.query!(uri, { kind: "colors" });
    expect(colors[0].result.colors).toMatchObject([{ red: 0, green: 0, blue: 1, alpha: 1 }]);
    expect(await workspace.query!(uri, { kind: "fixes" }, AbortSignal.abort())).toEqual([]);
    const updated = source.replace("p-[16px]", "p-4");
    await workspace.update(uri, updated, 2);
    expect((await workspace.query!(uri, { kind: "fixes" }))[0].result).toMatchObject({
      revision: fingerprint(updated),
      edits: [],
    });
    const fragment = `${css}\n@stillwind-`;
    await workspace.update(cssUri, fragment, 2);
    const ordinary = await workspace.query!(cssUri, {
      kind: "completion",
      offset: fragment.length,
    });
    expect(
      ordinary[0].result.completions?.some((item) => item.label === "@stillwind-utility"),
    ).toBe(false);
    const registry = await workspace.query!(cssUri, {
      kind: "completion",
      offset: fragment.length,
      registryDirectives: true,
    });
    expect(registry[0].result.completions).toContainEqual(
      expect.objectContaining({
        label: "@stillwind-utility",
        detail: "Registry authoring · Stillwind syntax",
      }),
    );
  } finally {
    for (const workspace of opened?.workspaces.values() ?? []) {
      await workspace.close();
    }
    await rm(root, { recursive: true, force: true });
  }
});

test("Node workers apply the preview settings of a configuration file", async () => {
  const root = await mkdtemp(path.resolve(import.meta.dirname, "../../host/.test-node-preview-"));
  const entry = path.join(root, "entry.tsx");
  const uri = pathToFileURL(entry).href;
  const source = 'import {style} from "stillwind/react"; export const card=style("p-rem");';
  let opened: Awaited<ReturnType<typeof openNodeWorkspaces>> | undefined;
  try {
    await writeFile(
      path.join(root, "stillwind.config.ts"),
      'export default {projects:[{css:"theme.css",files:["*.tsx"],preview:{pixelEquivalents:false}}]}',
    );
    await writeFile(
      path.join(root, "theme.css"),
      "@utility p-rem { padding:1rem; } @stillwind-slot utilities;",
    );
    await writeFile(entry, source);
    opened = await openNodeWorkspaces({ workspaceFolders: [pathToFileURL(root).href] });
    expect([...(opened.errors ?? [])]).toEqual([]);
    const workspace = [...opened.workspaces.values()][0];
    await workspace.update(uri, source, 1);
    const hover = await workspace.query!(uri, { kind: "hover", offset: source.indexOf("p-rem") });
    expect(hover[0].result.hover?.css).toContain("padding: 1rem;");
  } finally {
    for (const workspace of opened?.workspaces.values() ?? []) {
      await workspace.close();
    }
    await rm(root, { recursive: true, force: true });
  }
});
