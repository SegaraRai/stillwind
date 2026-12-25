import { subscribe, unsubscribe } from "node:diagnostics_channel";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { stillwind } from "@stillwind/integration/vite";
import { build } from "vite";
import { expect, test } from "vite-plus/test";

test("a build prepares the checker once for pages that an HTML entry imports dynamically", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-build-scope-"));
  const phases: string[] = [];
  const listener = (message: unknown) => {
    phases.push((message as { phase: string }).phase);
  };
  subscribe("stillwind:host:phase", listener);
  try {
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @utility blue{color:blue} @stillwind-slot utilities;\n",
    );
    await writeFile(
      path.join(root, "index.html"),
      '<!doctype html><script type="module" src="./main.ts"></script>\n',
    );
    await writeFile(
      path.join(root, "main.ts"),
      'import "./root.css";void import("./first.ts");void import("./second.ts");',
    );
    for (const [name, utility] of [
      ["first", "red"],
      ["second", "blue"],
    ]) {
      await writeFile(
        path.join(root, `${name}.ts`),
        `import {style} from "stillwind/react";import {${utility}} from "./tones.ts";export const props=style(${utility});`,
      );
    }
    await writeFile(
      path.join(root, "tones.ts"),
      'export const red = "red" as const;export const blue = "blue" as const;',
    );
    await writeFile(
      path.join(root, "stillwind.config.mts"),
      'export default {projects:[{css:"root.css",files:["*.ts"]}]};',
    );
    await build({
      root,
      configFile: false,
      logLevel: "silent",
      plugins: [stillwind()],
      build: {
        write: false,
        minify: false,
      },
    });
    expect(phases.filter((phase) => phase === "checker-prepare")).toHaveLength(1);
  } finally {
    unsubscribe("stillwind:host:phase", listener);
    await rm(root, { recursive: true, force: true, maxRetries: 5 });
  }
});

test("a build prepares the checker together for query-suffixed producers that wait for their turn", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-build-scope-"));
  const phases: string[] = [];
  const listener = (message: unknown) => {
    phases.push((message as { phase: string }).phase);
  };
  subscribe("stillwind:host:phase", listener);
  try {
    const parts = Array.from({ length: 8 }, (_, index) => index);
    await writeFile(
      path.join(root, "root.css"),
      "@utility red{color:red} @stillwind-slot utilities;\n",
    );
    await writeFile(
      path.join(root, "index.html"),
      '<!doctype html><script type="module" src="./main.ts"></script>\n',
    );
    await writeFile(
      path.join(root, "main.ts"),
      `import "./root.css";${parts.map((part) => `void import("./page.ts?part=${part}");`).join("")}`,
    );
    await writeFile(
      path.join(root, "page.ts"),
      'import {style} from "stillwind/react";import {red} from "./tones.ts";export const props=style(red);',
    );
    await writeFile(path.join(root, "tones.ts"), 'export const red = "red" as const;');
    await writeFile(
      path.join(root, "stillwind.config.mts"),
      'export default {projects:[{css:"root.css",files:["*.ts"]}]};',
    );
    await build({
      root,
      configFile: false,
      logLevel: "silent",
      plugins: [stillwind()],
      build: {
        write: false,
        minify: false,
      },
    });
    // The first producer can start before Vite requests the others. Each later producer waits
    // for it, so the next preparation covers all of them.
    expect(phases.filter((phase) => phase === "checker-prepare").length).toBeLessThanOrEqual(2);
  } finally {
    unsubscribe("stillwind:host:phase", listener);
    await rm(root, { recursive: true, force: true, maxRetries: 5 });
  }
});

/**
 * Creates a project in which each page uses its own utility of a plugin's `icon-*` family. The
 * plugin rejects `icon-broken` and returns CSS without a closing brace for `icon-malformed`.
 *
 * @param pages - Icon names of the pages that the entry imports dynamically.
 * @param unused - Icon names of project files that the entry does not import.
 * @returns The project directory and a function that builds it and returns its CSS.
 */
async function iconProject(pages: readonly string[], unused: readonly string[] = []) {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-build-scope-"));
  await writeFile(path.join(root, "root.css"), '@plugin "icons"; @stillwind-slot utilities;\n');
  await writeFile(
    path.join(root, "index.html"),
    '<!doctype html><script type="module" src="./main.ts"></script>\n',
  );
  await writeFile(
    path.join(root, "main.ts"),
    pages.map((name) => `void import("./${name}.ts");`).join(""),
  );
  for (const name of [...pages, ...unused]) {
    await writeFile(
      path.join(root, `${name}.ts`),
      `import {style} from "stillwind/react";export const props=style("icon-${name}");`,
    );
  }
  await writeFile(
    path.join(root, "stillwind.config.mts"),
    `const icons = {
      name: "icons",
      css: () => "@stillwind-dynamic icon-*;",
      resolve: ([candidate]: string[]) => {
        if (candidate === "icon-broken") {
          throw new Error("icon-broken has no drawing");
        }
        return "@utility " + candidate + " { --icon: " + candidate + (candidate === "icon-malformed" ? "" : "; }");
      },
    };
    export default { projects: [{ css: "root.css", files: ["*.ts"], plugins: [icons] }] };`,
  );
  return {
    root,
    build: async () => {
      const output = await build({
        root,
        configFile: false,
        logLevel: "silent",
        plugins: [stillwind()],
        build: { write: false, minify: false },
      });
      const chunks = (Array.isArray(output) ? output : [output]).flatMap((result) =>
        "output" in result ? result.output : [],
      );
      return chunks
        .flatMap((chunk) =>
          chunk.type === "asset" && chunk.fileName.endsWith(".css") ? [String(chunk.source)] : [],
        )
        .join("\n");
    },
  };
}

test("a build reloads the design system once for the plugin utilities of all pages", async () => {
  const pages = ["first", "second", "third", "fourth"];
  const project = await iconProject(pages, ["broken"]);
  const phases: string[] = [];
  const listener = (message: unknown) => {
    phases.push((message as { phase: string }).phase);
  };
  subscribe("stillwind:host:phase", listener);
  try {
    // A file outside the build uses the utility that the plugin rejects, which must not fail it.
    const css = await project.build();
    for (const name of pages) {
      expect(css).toContain(`--icon: icon-${name}`);
    }
    expect(phases.filter((phase) => phase === "plugin-reload")).toHaveLength(1);
  } finally {
    unsubscribe("stillwind:host:phase", listener);
    await rm(project.root, { recursive: true, force: true, maxRetries: 5 });
  }
});

test("malformed plugin CSS for a file outside the build does not fail the build", async () => {
  const project = await iconProject(["first", "second"], ["malformed"]);
  try {
    const css = await project.build();
    expect(css).toContain("--icon: icon-first");
    expect(css).toContain("--icon: icon-second");
  } finally {
    await rm(project.root, { recursive: true, force: true, maxRetries: 5 });
  }
});

test("a build fails with the plugin's error when a page uses a utility that the plugin rejects", async () => {
  const project = await iconProject(["first", "broken"]);
  try {
    await expect(project.build()).rejects.toThrow(/icon-broken has no drawing/);
  } finally {
    await rm(project.root, { recursive: true, force: true, maxRetries: 5 });
  }
});
