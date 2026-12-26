import { mkdtemp, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { expect, test } from "vite-plus/test";

import { TypeScriptFactsService } from "../../semantics/index.ts";
import { createFileSystemAnalysisHost } from "../filesystem.ts";
import { AnalysisProject } from "./project.ts";

test("prepared targets share checker inputs and keep failures and imported type edits scoped", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-"));
  const entry = path.join(root, "entry.ts");
  const other = path.join(root, "other.ts");
  const producer = path.join(root, "tokens.ts");
  const types = path.join(root, "chosen.d.ts");
  const broken = path.join(root, "broken.ts");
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
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @stillwind-slot utilities;",
    );
    await writeFile(types, "export type Chosen<A,B> = A;");
    await writeFile(
      producer,
      'import {style} from "stillwind/react"; import type {Chosen} from "./chosen"; export const first=style.ref("first"); export const second=style.ref("second"); export declare const selected:Chosen<typeof first,typeof second>;',
    );
    await writeFile(
      entry,
      'import {style} from "stillwind/react"; import {selected} from "./tokens"; export const value=style(selected,"red");',
    );
    await writeFile(
      other,
      'import {style} from "stillwind/react"; export const other=style("red");',
    );
    await writeFile(broken, "export const = ;");
    await project.prepare([entry, other, producer, broken]);
    const first = await project.analyze(entry);
    expect(first.status, JSON.stringify(first)).toBe("complete");
    const snapshots = project.checkerStats!.snapshots;
    expect((await project.analyze(broken)).graph?.generation).toBe("blocked");
    expect((await project.analyze(other)).status).toBe("complete");
    expect((await project.analyze(entry)).reports).toEqual(first.reports);
    expect(project.checkerStats).toMatchObject({
      starts: 1,
      snapshots,
      restarts: 0,
    });
    project.update(types, "export type Chosen<A,B> = B;", 1);
    const edited = await project.analyze(entry);
    expect(edited.status, JSON.stringify(edited)).toBe("complete");
    expect(
      edited.graph?.modules.find((module) => module.moduleId === "entry.ts")?.code,
    ).not.toEqual(first.graph?.modules.find((module) => module.moduleId === "entry.ts")?.code);
    project.update(types, "export type Chosen<A,B> = unknown;", 2);
    expect((await project.analyze(entry)).status).toBe("incomplete");
    expect((await project.analyze(other)).status).toBe("complete");
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("preparation discards buffers superseded while the host installs documents", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-"));
  const entry = path.join(root, "entry.ts");
  const css = path.join(root, "root.css");
  const host = createFileSystemAnalysisHost(
    {
      css: "root.css",
      files: ["*.ts"],
      typeFacts: false,
    },
    root,
  );
  const entered = Promise.withResolvers<void>();
  const released = Promise.withResolvers<void>();
  let first = true;
  const project = new AnalysisProject({
    ...host,
    setDocuments: async (documents) => {
      if (first) {
        first = false;
        entered.resolve();
        await released.promise;
      }
      await host.setDocuments(documents);
    },
  });
  try {
    const source = 'import {style} from "stillwind/react"; export const value=style("red");';
    await writeFile(entry, source);
    await writeFile(css, "@utility red{color:red} @stillwind-slot utilities;");
    const obsolete = project.prepare([entry]);
    await entered.promise;
    project.update(entry, source.replace("red", "blue"), 1);
    project.update(css, "@utility blue{color:blue} @stillwind-slot utilities;", 1);
    const current = project.analyze(entry);
    released.resolve();
    await obsolete;
    const result = await current;
    expect(result.status, JSON.stringify(result)).toBe("complete");
    expect(result.graph?.modules[0].css).toContain("color:blue");
    expect(result.graph?.sources[0].document.code).toBe(source.replace("red", "blue"));
  } finally {
    released.resolve();
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("failed CSS loading retains structured diagnostics in the analysis result", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-"));
  const entry = path.join(root, "entry.tsx");
  const css = path.join(root, "root.css");
  const project = new AnalysisProject(
    createFileSystemAnalysisHost(
      {
        css: "root.css",
        files: ["*.tsx"],
      },
      root,
    ),
  );
  try {
    await writeFile(css, "@theme {");
    await writeFile(entry, "export const value = 1;");
    expect(await project.analyze(entry)).toMatchObject({
      status: "incomplete",
      reports: [
        {
          code: "SW13002",
          primary: {
            location: {
              uri: pathToFileURL(css).href,
            },
          },
        },
      ],
    });
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("queued analysis discards an obsolete snapshot and reloads CSS from the next overlay", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-"));
  const entry = path.join(root, "entry.tsx");
  const css = path.join(root, "root.css");
  const host = createFileSystemAnalysisHost(
    {
      css: "root.css",
      files: ["**/*.tsx"],
    },
    root,
  );
  const entered = Promise.withResolvers<void>();
  const released = Promise.withResolvers<void>();
  let first = true;
  const project = new AnalysisProject({
    ...host,
    load: async (id) => {
      if (first) {
        first = false;
        entered.resolve();
        await released.promise;
      }
      const descriptor = host.describe(id);
      return {
        resolverId: id,
        ...descriptor,
        document: {
          ...descriptor.document,
          code: await host.read(id),
        },
      };
    },
  });
  try {
    await writeFile(css, "@utility red{color:red} @stillwind-slot utilities;");
    await writeFile(
      entry,
      'import {style} from "stillwind/react";export const props=style("red");',
    );
    const previous = project.analyze(entry);
    await entered.promise;
    project.update(
      entry,
      'import {style} from "stillwind/react";export const props=style("blue");',
      1,
    );
    project.update(css, "@utility blue{color:blue} @stillwind-slot utilities;", 1);
    const current = project.analyze(entry);
    released.resolve();
    expect(await previous).toMatchObject({ status: "stale", reports: [] });
    const result = await current;
    expect(result.status, result.error).toBe("complete");
    expect(result.reports).toEqual([]);
    expect(result.graph?.modules[0].css).toMatch(/color:\s*blue/);
  } finally {
    released.resolve();
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("analysis awaits asynchronous semantic queries and closes its host when semantic cleanup fails", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-"));
  const entry = path.join(root, "entry.tsx");
  const host = createFileSystemAnalysisHost(
    {
      css: "root.css",
      files: ["*.tsx"],
    },
    root,
  );
  let hostClosed = false;
  let service: TypeScriptFactsService | undefined;
  const project = new AnalysisProject(
    Object.assign(Object.create(host) as typeof host, {
      close: async () => {
        hostClosed = true;
        await host.close();
      },
    }),
    () => {
      const backend = (service = new TypeScriptFactsService(host.typeFactsEnvironment));
      return {
        resolveModules: async (...args) => backend.resolveModules(...args),
        collect: async (...args) => backend.collect(...args),
        collectAvailable: async (...args) => backend.collectAvailable(...args),
        invalidate: async () => backend.invalidate(),
        close: async () => {
          backend.close();
          throw new Error("checker cleanup failed");
        },
      };
    },
  );
  try {
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @stillwind-slot utilities;",
    );
    await writeFile(
      entry,
      'import {style} from "stillwind/react";const frames=style.keyframes({from:"red",to:"red"});const alias=frames;export const props=style(alias(""));',
    );
    const result = await project.analyze(entry);
    expect(service).toBeDefined();
    expect(result.status, JSON.stringify(result)).toBe("complete");
    expect(result.graph?.modules[0].css, JSON.stringify(result)).toMatch(/color:\s*red/);
    await expect(project.close()).rejects.toThrow("Failed to close Stillwind analysis services");
    expect(hostClosed).toBe(true);
  } finally {
    await Promise.allSettled([project.close()]);
    await rm(root, { recursive: true, force: true });
  }
});

test("analysis lists each import that traversal follows once", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-"));
  const entry = path.join(root, "entry.ts");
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
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @stillwind-slot utilities;",
    );
    await writeFile(
      path.join(root, "base.ts"),
      'import {style} from "stillwind/react"; export const base=style.ref("base");',
    );
    await writeFile(
      path.join(root, "tokens.ts"),
      'import {style} from "stillwind/react"; import {base} from "./base"; export const first=style(base,"red"); export const second=style(base,"red");',
    );
    await writeFile(
      entry,
      'import {style} from "stillwind/react"; import {first, second} from "./tokens"; export const value=style(first, second);',
    );
    const result = await project.analyze(entry);
    expect(result.status, JSON.stringify(result)).toBe("complete");
    const requests = result.graph!.dependencies.map(
      ({ importer, specifier }) => `${path.basename(importer)} ${specifier}`,
    );
    expect(requests).toContain("tokens.ts ./base");
    expect(requests.length).toBe(new Set(requests).size);
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("analyzing entries together returns the result that each entry has alone", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-"));
  const files = ["base.ts", "tokens.ts", "first.ts", "second.ts", "plain.ts", "broken.ts"].map(
    (name) => path.join(root, name),
  );
  const open = () =>
    new AnalysisProject(
      createFileSystemAnalysisHost(
        {
          css: "root.css",
          files: ["*.ts"],
          tsconfig: false,
        },
        root,
      ),
    );
  const together = open();
  const alone = open();
  try {
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @utility blue{color:blue} @stillwind-slot utilities;",
    );
    await writeFile(
      files[0],
      'import {style} from "stillwind/react"; export const base=style.ref("base");',
    );
    await writeFile(
      files[1],
      'import {style} from "stillwind/react"; import {base} from "./base"; export const first=style(base,"red"); export const second=style(base,"blue blue");',
    );
    await writeFile(
      files[2],
      'import {style} from "stillwind/react"; import {first} from "./tokens"; export const value=style(first,"blue red");',
    );
    await writeFile(
      files[3],
      'import {style} from "stillwind/react"; import {second} from "./tokens"; import {missing} from "./missing"; export const value=style(second, missing);',
    );
    await writeFile(
      files[4],
      'import {style} from "stillwind/react"; export const value=style("red");',
    );
    await writeFile(files[5], "export const = ;");

    const results = await together.analyzeAll(files);
    for (const [index, file] of files.entries()) {
      const expected = await alone.analyze(file);
      const actual = results[index];
      expect(actual.status, file).toBe(expected.status);
      expect(actual.reports, file).toEqual(expected.reports);
      expect(actual.graph?.dependencies, file).toEqual(expected.graph?.dependencies);
      expect(actual.graph?.unverified, file).toEqual(expected.graph?.unverified);
      expect(actual.graph?.generation, file).toBe(expected.graph?.generation);
      expect(await together.query(file, { kind: "sort" }), file).toEqual(
        await alone.query(file, { kind: "sort" }),
      );
    }
    expect(results.map((result) => result.status)).toContain("incomplete");
    expect(results[5].graph?.generation).toBe("blocked");
  } finally {
    await together.close();
    await alone.close();
    await rm(root, { recursive: true, force: true });
  }
});

test("an edited project answers like a new project and asks the checker once for each edit", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, "../.test-analysis-"));
  const [base, tokens, entry, other, opened] = [
    "base.ts",
    "tokens.ts",
    "entry.ts",
    "other.ts",
    "opened.ts",
  ].map((name) => path.join(root, name));
  const open = () =>
    new AnalysisProject(
      createFileSystemAnalysisHost({ css: "root.css", files: ["*.ts"], tsconfig: false }, root),
    );
  const style = 'import {style} from "stillwind/react";';
  const project = open();
  try {
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @utility blue{color:blue} @stillwind-slot utilities;",
    );
    await writeFile(
      base,
      `${style} export const first=style.ref("first"); export const second=style.ref("second"); export const base=first;`,
    );
    await writeFile(tokens, 'export {base as token} from "./base";');
    await writeFile(
      entry,
      `${style} import {token} from "./tokens"; export const value=style(token,"red");`,
    );
    await writeFile(other, `${style} export const other=style("red");`);
    await writeFile(opened, `${style} export const opened=style("blue");`);
    await project.prepare([entry, other]);
    await project.analyze(entry);

    const buffers = new Map<string, string>();
    const edits: [file: string, source: string][] = [
      // The entry, whose unchanged imports keep their facts.
      [entry, `${style} import {token} from "./tokens"; export const value=style(token,"blue");`],
      // An indirect import that changes the facts of the unedited entry.
      [
        base,
        `${style} export const first=style.ref("first"); export const second=style.ref("second"); export const base=second;`,
      ],
      // A source that no analysis has read.
      [opened, `${style} export const opened=style("red");`],
      [
        entry,
        `${style} import {token} from "./tokens"; import {opened} from "./opened"; export const value=style(token,opened,"blue");`,
      ],
    ];
    for (const [index, [file, source]] of edits.entries()) {
      buffers.set(file, source);
      const snapshots = project.checkerStats!.snapshots;
      project.update(file, source, index + 1);
      const colors = await project.query(entry, { kind: "colors" });
      expect(project.checkerStats!.snapshots - snapshots, `edit ${index}`).toBeLessThanOrEqual(1);

      const fresh = open();
      try {
        for (const [id, text] of buffers) {
          fresh.update(id, text, 1);
        }
        const expected = await fresh.analyze(entry);
        const actual = await project.analyze(entry);
        expect(actual.status, `edit ${index}`).toBe("complete");
        expect(actual.reports, `edit ${index}`).toEqual(expected.reports);
        const outputs = (result: typeof actual) =>
          result
            .graph!.modules.map(({ moduleId, code, css }) => ({ moduleId, code, css }))
            .sort((a, b) => (a.moduleId < b.moduleId ? -1 : 1));
        expect(outputs(actual), `edit ${index}`).toEqual(outputs(expected));
        expect(colors, `edit ${index}`).toEqual(await fresh.query(entry, { kind: "colors" }));
      } finally {
        await fresh.close();
      }
    }

    // A closed file that another program changes on disk.
    const starts = project.checkerStats!.starts;
    const previous = await project.analyze(entry);
    await writeFile(
      tokens,
      `${style} export {base} from "./base"; export const token=style.ref("token");`,
    );
    project.refreshFiles([tokens]);
    const changed = await project.analyze(entry);
    expect(changed.status).toBe("complete");
    const code = (result: typeof changed) =>
      result.graph?.modules.find((module) => module.moduleId === "entry.ts")?.code;
    expect(code(changed)).not.toEqual(code(previous));
    expect(project.checkerStats!.starts).toBe(starts);

    // A deleted file changes import resolution.
    await rm(tokens);
    project.refreshFiles([tokens]);
    expect((await project.analyze(entry)).status).toBe("incomplete");
  } finally {
    await project.close();
    await rm(root, { recursive: true, force: true });
  }
});
