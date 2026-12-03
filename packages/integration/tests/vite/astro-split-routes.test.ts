import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { stillwind } from "@stillwind/integration/astro";
import { build } from "astro";
import { expect, onTestFinished, test } from "vite-plus/test";

test("Astro split pages link the stylesheets of their rendered routes once", async () => {
  const root = await mkdtemp(path.join(import.meta.dirname, ".test-astro-split-routes-"));
  onTestFinished(() => rm(root, { recursive: true, force: true }));
  const files = {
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
  };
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
    ],
    build: {
      inlineStylesheets: "never",
    },
  });
  const dist = path.join(root, "dist");
  /**
   * Reads the stylesheet links of a generated page with the margins that their stylesheets declare.
   *
   * @param page - Page directory below `dist`, or an empty string for the index page.
   * @returns One entry for each link in document order.
   */
  const links = async (page: string) => {
    const html = await readFile(path.join(dist, page, "index.html"), "utf8");
    return Promise.all(
      [...html.matchAll(/<link rel="stylesheet" href="([^"]+)">/g)].map(async ([, href]) => {
        const css = await readFile(path.join(dist, href!), "utf8");
        return { href, margins: [...css.matchAll(/margin:\s*(\d+)px/g)].map((match) => match[1]) };
      }),
    );
  };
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
