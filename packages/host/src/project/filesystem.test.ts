import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { prepareSource } from "@stillwind/projection";
import { expect, test } from "vite-plus/test";

import { fileModuleDescriptor } from "../compilation/index.ts";
import { AnalysisProject } from "./analysis/project.ts";
import { createFileSystemAnalysisHost } from "./filesystem.ts";
import { AnalysisWorkspace } from "./workspace.ts";

const css =
  "@utility red { color: red; } @utility blue { color: blue; } @stillwind-slot utilities;";

test("Astro sorting follows component imports and contextual methods without requiring unrelated identities", async () => {
  const root = await mkdtemp(
    path.resolve(import.meta.dirname, "../../../integration/.test-analysis-"),
  );
  const entry = path.join(root, "Entry.astro");
  const child = path.join(root, "Child.astro");
  const host = createFileSystemAnalysisHost({ css: "root.css", files: ["*.astro"] }, root);
  const project = new AnalysisProject(host);
  const source = `---
import {style} from "stillwind/astro";
import Child from "./Child.astro";
import {label} from "./labels";

const card = style("blue red");
type Transformer = {
  preprocess(options: {
    labels: {
      start: number;
    }[],
  }): void;
  line(node: {
    children: unknown[];
  }): void;
};

const transformer: Transformer = {
  preprocess(options) {
    options.labels.filter((label) => label.start > 0).map((label) => ({ ...label }));
  },
  line(node) {
    node.children.push({
      type: "text",
      value: label,
    });
  },
};
---

<div {...card}><Child /></div>`;
  try {
    await writeFile(path.join(root, "root.css"), css);
    await writeFile(path.join(root, "labels.ts"), 'export const label = "label";');
    await writeFile(entry, source);
    project.update(child, "<span>child</span>", 1);
    for (const extension of ["astro", "vue", "svelte"]) {
      const id = path.join(root, `Buffered.${extension}`);
      await host.setDocuments(new Map([[id, "buffer"]]));
      expect(await host.resolve(`./Buffered.${extension}`, entry)).toEqual({
        id,
      });
      expect(await host.resolve(`./Missing.${extension}`, entry)).toBeNull();
    }
    const packageRoot = path.join(root, "node_modules", "component");
    await mkdir(packageRoot, { recursive: true });
    await writeFile(
      path.join(packageRoot, "package.json"),
      JSON.stringify({
        exports: {
          "./Head.astro": {
            import: "./Imported.astro",
            require: "./Missing.astro",
          },
        },
      }),
    );
    const imported = path.join(packageRoot, "Imported.astro");
    await writeFile(imported, "<meta name='test' />");
    expect(await host.resolve("component/Head.astro", entry)).toEqual({
      id: imported,
    });
    const result = await project.analyze(entry);
    expect(
      result.status,
      result.error ??
        JSON.stringify({
          dependencies: result.graph?.dependencies,
          unverified: result.graph?.unverified,
        }),
    ).toBe("complete");
    expect(
      result.graph?.dependencies.filter((dependency) => dependency.status === "unresolved"),
    ).toEqual([]);
    const sorted = await project.query(entry, {
      kind: "sort",
    });
    expect(sorted?.edits).toContainEqual(
      expect.objectContaining({
        newText: "red blue",
      }),
    );
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("source services select configured or isolated TypeScript settings", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-analysis-"));
  const hosts: ReturnType<typeof createFileSystemAnalysisHost>[] = [];
  try {
    await writeFile(
      path.join(root, "tsconfig.json"),
      JSON.stringify({
        compilerOptions: {
          paths: {
            "@token": ["./token.ts"],
          },
        },
      }),
    );
    await writeFile(path.join(root, "token.ts"), "export const token = 'red';");
    const configured = createFileSystemAnalysisHost(
      {
        css: "root.css",
        files: ["**/*.tsx"],
      },
      root,
    );
    const isolated = createFileSystemAnalysisHost(
      {
        css: "root.css",
        files: ["**/*.tsx"],
        tsconfig: false,
      },
      root,
    );
    hosts.push(configured, isolated);
    expect(configured.typeFactsEnvironment.project).toEqual({
      kind: "configured",
      configPath: path.join(root, "tsconfig.json"),
    });
    expect(isolated.typeFactsEnvironment.project).toEqual({ kind: "isolated" });
  } finally {
    await Promise.all(hosts.map((host) => host.close()));
    await rm(root, { recursive: true, force: true });
  }
});

test("filesystem analysis follows selected barrel exports, uses explicit tsconfig aliases, and reads unsaved dependencies", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-analysis-"));
  const entry = path.join(root, "consumer.tsx");
  const tokens = path.join(root, "tokens.ts");
  await writeFile(
    path.join(root, "tsconfig.app.json"),
    JSON.stringify({
      compilerOptions: {
        paths: {
          "@tokens": ["./barrel.ts"],
        },
      },
    }),
  );
  const project = new AnalysisProject(
    createFileSystemAnalysisHost(
      {
        css: "root.css",
        files: ["**/*.tsx"],
        tsconfig: "tsconfig.app.json",
      },
      root,
    ),
  );
  try {
    await writeFile(path.join(root, "root.css"), css);
    await writeFile(
      entry,
      'import { style } from "stillwind/react"; import { token } from "@tokens"; export const props = style(token(""));',
    );
    await writeFile(
      path.join(root, "barrel.ts"),
      'export { token } from "./tokens.js"; export { other } from "./never-read";',
    );
    await writeFile(
      tokens,
      'import { style } from "stillwind/react"; export const token = style.keyframes({from:"red",to:"red"});',
    );
    const first = await project.analyze(entry);
    expect(first.status, first.error ?? JSON.stringify(first.graph)).toBe("complete");
    expect(first.reports).toEqual([]);
    expect(first.graph?.dependencies.map((dependency) => dependency.specifier)).toEqual([
      "@tokens",
      "./tokens.js",
    ]);
    expect(first.graph?.modules.find((module) => module.moduleId === "consumer.tsx")?.css).toMatch(
      /color:\s*red/,
    );
    project.update(
      tokens,
      'import { style } from "stillwind/react"; export const token = style.keyframes({from:"blue",to:"blue"});',
      1,
    );
    const second = await project.analyze(entry);
    expect(second.status, second.error).toBe("complete");
    expect(second.graph?.modules.find((module) => module.moduleId === "consumer.tsx")?.css).toMatch(
      /color:\s*blue/,
    );
    expect(project.checkerStats).toMatchObject({
      starts: 1,
      snapshots: expect.any(Number),
      incrementalSnapshots: expect.any(Number),
    });
    project.update(
      tokens,
      'import { style } from "stillwind/react"; export const token = style.keyframes({from:"blue",to:"blue"}); export const unused = style("missing");',
      2,
    );
    const findings = await project.analyze(entry);
    expect(findings.reports).toEqual([
      expect.objectContaining({
        code: "unknown-utility",
        primary: expect.objectContaining({
          location: expect.objectContaining({ uri: expect.stringContaining("tokens.ts") }),
        }),
      }),
    ]);
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("missing imports recover after file creation and failed syntax retains original diagnostics", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-analysis-"));
  const entry = path.join(root, "consumer.tsx");
  const project = new AnalysisProject(
    createFileSystemAnalysisHost({ css: "root.css", files: ["**/*.tsx"] }, root),
  );
  try {
    await writeFile(path.join(root, "root.css"), css);
    await writeFile(
      entry,
      'import { style } from "stillwind/react"; import { token } from "./tokens"; export const props = style(token(""));',
    );
    const missing = await project.analyze(entry);
    expect(missing.status).toBe("incomplete");
    expect(missing.graph?.dependencies).toContainEqual(
      expect.objectContaining({ specifier: "./tokens", status: "unresolved" }),
    );
    await writeFile(
      path.join(root, "tokens.ts"),
      'import { style } from "stillwind/react"; export const token = style.keyframes({from:"red",to:"red"});',
    );
    project.invalidate();
    const recovered = await project.analyze(entry);
    expect(recovered.status, JSON.stringify(recovered.graph)).toBe("complete");
    project.update(entry, "const broken = (", 1);
    const broken = await project.analyze(entry);
    expect(broken.reports[0]).toMatchObject({
      severity: "error",
      primary: { location: { uri: expect.stringContaining("consumer.tsx") } },
    });
    expect(broken.error).toBeUndefined();
    project.update(entry, "export const ordinary = 1", 2);
    expect((await project.analyze(entry)).reports).toEqual([]);
    expect((await project.analyze(entry, AbortSignal.abort())).status).toBe("cancelled");
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("imports without source leave analysis incomplete only when a macro input needs their types", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-analysis-"));
  const project = new AnalysisProject(
    createFileSystemAnalysisHost({ css: "root.css", files: ["*.tsx"], tsconfig: false }, root),
  );
  /**
   * Analyzes an entry that selects a style with an imported value, or passes the value to `style()`.
   *
   * @param specifier - Import request of the value.
   * @param input - Expression that `style()` receives.
   * @returns Analysis status and the recorded status of each import that analysis followed.
   */
  const analyze = async (specifier: string, input: string) => {
    const entry = path.join(root, "entry.tsx");
    await writeFile(
      entry,
      `import {style} from "stillwind/react"; import data from "${specifier}";
const styles = {a: style("red"), b: style("blue")};
export const value = style(${input});`,
    );
    project.invalidate();
    const result = await project.analyze(entry);
    expect(result.error).toBeUndefined();
    return {
      status: result.status,
      dependencies: Object.fromEntries(
        result.graph!.dependencies.map((dependency) => [dependency.specifier, dependency.status]),
      ),
    };
  };
  const selected = 'styles[(data.on ? "a" : "b") as "a" | "b"]';
  try {
    await writeFile(path.join(root, "root.css"), css);
    await writeFile(path.join(root, "data.json"), '{"on":true}');
    await writeFile(path.join(root, "broken.ts"), "export default = ;");
    const untyped = path.join(root, "node_modules", "untyped");
    await mkdir(untyped, { recursive: true });
    await writeFile(path.join(untyped, "package.json"), '{"type":"module","exports":"./index.js"}');
    await writeFile(path.join(untyped, "index.js"), "export default {on: true};");

    expect(await analyze("./data.json", selected)).toEqual({
      status: "complete",
      dependencies: { "./data.json": "types" },
    });
    for (const specifier of ["untyped", "./missing.svg"]) {
      const dependencies = { [specifier]: "unresolved" };
      expect(await analyze(specifier, selected)).toEqual({ status: "complete", dependencies });
      expect(await analyze(specifier, "data")).toEqual({ status: "incomplete", dependencies });
    }
    // A dependency with a syntax error can hide findings, whatever the entry reads from it.
    expect(await analyze("./broken", selected)).toEqual({
      status: "incomplete",
      dependencies: { "./broken": "unsupported" },
    });
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("unavailable declaration bodies and checker failures keep local diagnostics without source errors", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-analysis-"));
  const entry = path.join(root, "entry.tsx");
  const projects: AnalysisProject[] = [];
  try {
    await writeFile(path.join(root, "root.css"), css);
    await writeFile(
      path.join(root, "globals.d.ts"),
      'declare module "virtual:assets" { import {style} from "stillwind/react"; export const props: ReturnType<typeof style>; export const ref: ReturnType<typeof style.ref>; export const frames: ReturnType<typeof style.keyframes>; }',
    );
    await writeFile(
      path.join(root, "tsconfig.json"),
      JSON.stringify({
        compilerOptions: { moduleResolution: "bundler", module: "esnext" },
        files: ["globals.d.ts"],
      }),
    );
    await writeFile(
      entry,
      'import {style} from "stillwind/react";import {props,ref,frames} from "virtual:assets";export const local=style("missing");export const a=style(props);export const b=style(ref.asContainer());export const c=style(frames(""));',
    );
    const normal = new AnalysisProject(
      createFileSystemAnalysisHost({ css: "root.css", files: ["*.tsx"] }, root),
    );
    const unavailable = new AnalysisProject(
      createFileSystemAnalysisHost({ css: "root.css", files: ["*.tsx"] }, root),
      () => {
        throw new Error("checker transport unavailable");
      },
    );
    const disabled = new AnalysisProject(
      createFileSystemAnalysisHost({ css: "root.css", files: ["*.tsx"], typeFacts: false }, root),
    );
    projects.push(normal, unavailable, disabled);
    for (const project of projects) {
      const result = await project.analyze(entry);
      expect(result.status, JSON.stringify(result)).toBe("incomplete");
      expect(result.error).toBeUndefined();
      // Only checker facts identify `props` as a style result with an unknown declaration.
      expect(result.reports.map((report) => report.code).sort()).toEqual(
        project === normal ? ["unknown-utility", "unverified-style-base"] : ["unknown-utility"],
      );
      expect(result.graph?.unverified.length).toBeGreaterThan(0);
      expect(result.graph?.generation).toBe("blocked");
      expect(result.graph?.modules[0].code).toBeNull();
      expect(result.graph?.modules[0].css).toBe("");
      if (project === normal) {
        expect(result.graph?.dependencies).toContainEqual(
          expect.objectContaining({ specifier: "virtual:assets", status: "types" }),
        );
      }
    }
    disabled.update(
      entry,
      'import {style} from "stillwind/react";import {ref} from "virtual:assets";ref.asContainer();export const local=style("red missing");',
      1,
    );
    const recognition = await disabled.analyze(entry);
    expect(recognition.status).toBe("incomplete");
    expect(recognition.graph?.unverified.length).toBeGreaterThan(0);
    expect(recognition.reports.map((report) => report.code)).toEqual(["unknown-utility"]);
    expect(recognition.graph?.generation).toBe("complete");
    expect(recognition.graph?.modules[0].code).not.toBeNull();
    expect(recognition.graph?.modules[0].css).toMatch(/color:\s*red/);
  } finally {
    await Promise.all(projects.map((project) => project.close()));
    await rm(root, { recursive: true, force: true });
  }
});

test("diagnostic scopes exclude dependencies and globals from target enumeration while checker queries retain them", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-workspace-"));
  let workspace: AnalysisWorkspace | undefined;
  try {
    await writeFile(path.join(root, "root.css"), css);
    await writeFile(
      path.join(root, "stillwind.config.ts"),
      'export default {projects:[{css:"root.css",files:["*.tsx"],exclude:["ignored.tsx"],tsconfig:"tsconfig.app.json"}]};',
    );
    await writeFile(
      path.join(root, "tsconfig.app.json"),
      JSON.stringify({
        compilerOptions: {
          module: "esnext",
          moduleResolution: "bundler",
          paths: { "@frames": ["./dependency.ts"] },
        },
        files: ["ambient.d.ts"],
      }),
    );
    await writeFile(path.join(root, "ambient.d.ts"), "declare const extra: string;");
    await writeFile(
      path.join(root, "entry.tsx"),
      'import {style} from "stillwind/react";import {frames} from "@frames";export const props=style(frames(""));',
    );
    await writeFile(path.join(root, "ignored.tsx"), "const broken=(");
    await writeFile(
      path.join(root, "dependency.ts"),
      'import {style} from "stillwind/react";export const frames=style.keyframes({from:"red",to:"red"});export const other=style("missing");',
    );
    workspace = await AnalysisWorkspace.open(path.join(root, "stillwind.config.ts"));
    expect(
      (await workspace.targets(workspace.projects[0])).map((file) => path.basename(file)),
    ).toEqual(["entry.tsx"]);
    const [result] = await workspace.lint();
    expect(result.result.status, JSON.stringify(result)).toBe("complete");
    expect(result.result.graph?.modules.map((module) => module.moduleId)).toContain(
      "dependency.ts",
    );
    expect(result.result.reports).toEqual([]);
    expect(await workspace.analyze(path.join(root, "ignored.tsx"))).toEqual([]);
  } finally {
    await workspace?.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("source and projection providers supply virtual implementations and captured documents", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-provider-"));
  const entry = path.join(root, "entry.tsx");
  const dependency = path.join(root, "virtual.ts");
  const project = new AnalysisProject(
    createFileSystemAnalysisHost(
      {
        css: "root.css",
        files: ["*.tsx"],
        sources: {
          kind: "custom",
          supports: () => true,
          resolve: async (specifier) => (specifier === "virtual:frames" ? dependency : null),
          load: async (id, context) => {
            const descriptor = fileModuleDescriptor(root, id);
            return {
              resolverId: id,
              ...descriptor,
              document: {
                ...descriptor.document,
                code:
                  context.documents.get(id) ??
                  (id === entry
                    ? 'import {style} from "stillwind/react";import {frames} from "virtual:frames";export const props=style(frames(""));'
                    : 'import {style} from "stillwind/react";export const frames=style.keyframes({from:"red",to:"red"});'),
              },
            };
          },
        },
        projection: { kind: "custom", prepare: prepareSource },
      },
      root,
    ),
  );
  try {
    await writeFile(path.join(root, "root.css"), css);
    const first = await project.analyze(entry);
    expect(first.status, JSON.stringify(first)).toBe("complete");
    expect(first.graph?.modules.find((module) => module.moduleId === "entry.tsx")?.css).toMatch(
      /color:\s*red/,
    );
    project.update(
      dependency,
      'import {style} from "stillwind/react";export const frames=style.keyframes({from:"blue",to:"blue"});',
      1,
    );
    const second = await project.analyze(entry);
    expect(second.status, JSON.stringify(second)).toBe("complete");
    expect(second.graph?.modules.find((module) => module.moduleId === "entry.tsx")?.css).toMatch(
      /color:\s*blue/,
    );
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("filesystem analysis orders modules by their script imports and reports an ordering cycle", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-analysis-"));
  const select = path.join(root, "select.tsx");
  const item = path.join(root, "select-item.tsx");
  await writeFile(
    path.join(root, "tsconfig.json"),
    JSON.stringify({
      compilerOptions: {
        jsx: "preserve",
        paths: {
          "@/*": ["./*"],
        },
      },
    }),
  );
  const host = createFileSystemAnalysisHost({ css: "root.css", files: ["**/*.tsx"] }, root);
  const project = new AnalysisProject(host);
  try {
    await writeFile(path.join(root, "root.css"), css);
    await writeFile(
      select,
      'import { style } from "stillwind/react"; import { Item } from "@/select-item"; export const label = "label"; export const Select = () => <div {...style("red")}><Item /></div>;',
    );
    await writeFile(
      item,
      'import { style } from "stillwind/react"; import { label } from "./select"; export const Item = () => <div {...style("blue")}>{label}</div>;',
    );
    const packageRoot = path.join(root, "node_modules", "component");
    await mkdir(packageRoot, { recursive: true });
    await writeFile(path.join(packageRoot, "package.json"), JSON.stringify({ main: "index.js" }));
    await writeFile(path.join(packageRoot, "index.js"), "export const x = 1;");
    expect(await host.resolveOrdering?.("component", select)).toEqual({
      id: path.join(packageRoot, "index.js"),
      external: true,
    });
    expect(await host.resolveOrdering?.("@/select-item", select)).toEqual({ id: item });
    await project.analyze(select);
    const result = await project.analyze(item);
    expect(result.status, result.error).toBe("complete");
    expect(result.reports.map((report) => report.code)).toContain("cyclic-style-order");
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});
