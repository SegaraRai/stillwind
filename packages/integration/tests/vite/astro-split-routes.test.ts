import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { stillwind } from "@stillwind/integration/astro";
import { build, type AstroIntegration } from "astro";
import { expect, onTestFinished, test } from "vite-plus/test";

/**
 * Builds a static Astro site with split emission in a temporary directory.
 *
 * @param files - Project files by path relative to the root, including `root.css`.
 * @param integrations - Creates the integrations that run after Stillwind from the project root.
 * @returns A function that reads the stylesheet links of a generated page with the margins that
 * their stylesheets declare, one entry for each link in document order. It takes the page
 * directory below `dist`, or an empty string for the index page.
 */
async function buildSite(
  files: Record<string, string>,
  integrations: (root: string) => AstroIntegration[] = () => [],
) {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-astro-split-routes-"));
  onTestFinished(() => rm(root, { recursive: true, force: true }));
  for (const [file, content] of Object.entries(files)) {
    await mkdir(path.dirname(path.join(root, file)), { recursive: true });
    await writeFile(path.join(root, file), content);
  }
  await build({
    root,
    configFile: false,
    logLevel: "silent",
    integrations: [
      stillwind({
        configFile: false,
        css: path.join(root, "root.css"),
        emission: "split",
      }),
      ...integrations(root),
    ],
    build: {
      inlineStylesheets: "never",
    },
  });
  const dist = path.join(root, "dist");
  return async (page: string) => {
    const html = await readFile(path.join(dist, page, "index.html"), "utf8");
    return Promise.all(
      [...html.matchAll(/<link rel="stylesheet" href="([^"]+)">/g)].map(async ([, href]) => {
        const css = await readFile(path.join(dist, href!), "utf8");
        return { href, margins: [...css.matchAll(/margin:\s*(\d+)px/g)].map((match) => match[1]) };
      }),
    );
  };
}

test("Astro split pages link the stylesheets of their rendered routes once", async () => {
  const links = await buildSite({
    "root.css": `@utility home { margin: 11px; }
@utility other { margin: 22px; }
@utility lazy { margin: 33px; }
@layer utilities { @stillwind-slot utilities; }`,
    "src/Lazy.astro": `---
import { style } from 'stillwind/astro';
---
<p {...style('lazy')}>Lazy</p>`,
    "src/pages/index.astro": `---
import { style } from 'stillwind/astro';
---
<html><head><title>Home</title></head><body><p {...style('home')}>Home</p></body></html>`,
    "src/pages/other.astro": `---
import { style } from 'stillwind/astro';
---
<html><head><title>Other</title></head><body><p {...style('other')}>Other</p></body></html>`,
    // A content collection entry that `render()` loads reaches the page through a dynamic import.
    "src/pages/lazy.astro": `---
const { default: Lazy } = await import('../Lazy.astro');
---
<html><head><title>Lazy</title></head><body><Lazy /></body></html>`,
    "src/pages/rewrite.astro": `---
import { style } from 'stillwind/astro';
if (Astro.url.pathname.startsWith('/rewrite')) {
  return Astro.rewrite('/other');
}
---
<html><head><title>Rewrite</title></head><body><p {...style('home')}>Rewrite</p></body></html>`,
  });
  /**
   * Lists the margins that the stylesheets of a page declare.
   *
   * @param page - Page directory below `dist`, or an empty string for the index page.
   * @returns Margins in pixels, sorted.
   */
  const margins = async (page: string) =>
    (await links(page)).flatMap((link) => link.margins).toSorted();
  const rewrite = await links("rewrite");

  expect(await margins("")).toEqual(["11"]);
  expect(await margins("other")).toEqual(["22"]);
  expect(await margins("lazy")).toEqual(["33"]);
  expect(rewrite.flatMap((link) => link.margins)).toEqual(["22"]);
  expect(new Set(rewrite.map((link) => link.href)).size).toBe(rewrite.length);
});

test("Astro split pages link the stylesheets of client:only components and their imports", async () => {
  // A renderer that mounts a function component in the browser and renders nothing on the server.
  const renderer = (root: string): AstroIntegration => ({
    name: "test-renderer",
    hooks: {
      "astro:config:setup": ({ addRenderer }) => {
        addRenderer({
          name: "test-renderer",
          serverEntrypoint: path.join(root, "renderer/server.js"),
          clientEntrypoint: path.join(root, "renderer/client.js"),
        });
      },
    },
  });
  const links = await buildSite(
    {
      "root.css": `@utility home { margin: 11px; }
@utility island { margin: 44px; }
@utility child { margin: 55px; }
@layer utilities { @stillwind-slot utilities; }`,
      "renderer/server.js": `export default {
  name: "test-renderer",
  check: () => false,
  renderToStaticMarkup: async () => ({ html: "" }),
};`,
      "renderer/client.js": "export default (element) => (Component) => Component(element);",
      "src/child.ts": `import { style } from 'stillwind/react';
export const child = style('child');`,
      "src/Island.ts": `import { style } from 'stillwind/react';
import { child } from './child.ts';
const island = style('island');
export default function Island(element) {
  element.className = [island.className, child.className].join(' ');
}`,
      "src/pages/index.astro": `---
import { style } from 'stillwind/astro';
import Island from '../Island.ts';
---
<html><head><title>Home</title></head><body><p {...style('home')}>Home</p><Island client:only="test-renderer" /></body></html>`,
    },
    (root) => [renderer(root)],
  );

  expect((await links("")).flatMap((link) => link.margins).toSorted()).toEqual(["11", "44", "55"]);
});
