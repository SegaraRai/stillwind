import { posix } from "node:path";

import type { Rollup } from "vite";

import type { StylesheetManifest } from "./build.ts";
import { manifestKey, producerPrefix } from "./module-ids.ts";
import type { ViteProject } from "./project.ts";

/**
 * Browser code that keeps loader links across Astro ClientRouter navigations.
 *
 * Astro removes each head element that the incoming document does not contain, and the chunk that
 * added a link does not run again, so the link would stay missing. Astro keeps an old stylesheet
 * link when the incoming head has a link with the same `href`, and each incoming link matches one
 * old link. The listener therefore copies each loader link while the incoming head has fewer links
 * with its `href` than the current head, which also keeps repeated split occurrences. One listener
 * serves all chunks in a document.
 */
const persistAcrossSwaps = `const key = Symbol.for("stillwind.persistLinks");
  if (!globalThis[key]) {
    globalThis[key] = true;
    document.addEventListener("astro:before-swap", (event) => {
      const head = event.newDocument.head;
      const count = (parent, href) =>
        [...parent.querySelectorAll('link[rel="stylesheet"]')].filter((l) => l.getAttribute("href") === href).length;
      for (const link of document.head.querySelectorAll("link[data-stillwind-loader]")) {
        const href = link.getAttribute("href");
        if (count(head, href) < count(document.head, href)) {
          head.append(link.cloneNode());
        }
      }
    });
  }`;

/**
 * Browser code that keeps one stylesheet link per registered split occurrence, in manifest order.
 *
 * It expects `state.parts` to map occurrence IDs to their manifest order and absolute URL. Hosts
 * insert their own links for the CSS in chunk metadata, such as SSR links, Vite preloads, and
 * route links. Their order follows chunk loading instead of the manifest: a route part can follow
 * the trailing common part. The sync therefore adopts an untagged link with the URL of an
 * occurrence instead of adding a second sheet, and moves it between the tagged occurrences around
 * it. When a host link appears for an occurrence that a loader link already serves, the host link
 * takes that position and the loader link is removed, so only links that the loader created are
 * ever removed. A head observer repeats the sync because hosts add or remove their links after the
 * chunk has run; a sync that finds every occurrence in place changes nothing, which ends the
 * observer cycle. Links tagged with IDs of another build are ignored for placement.
 */
const splitLinkSync = `state.sync ??= () => {
    const head = document.head;
    const links = () => [...head.querySelectorAll('link[rel="stylesheet"]')];
    const order = (l) => Number(l.dataset.stillwindOrder);
    for (const [id, p] of [...state.parts].sort((a, b) => a[1].order - b[1].order)) {
      const current = links();
      let link = current.find((l) => l.dataset.stillwindPart === id);
      const host = current.find((l) => l.dataset.stillwindPart === undefined && l.href === p.href);
      if (host && (!link || link.dataset.stillwindLoader !== undefined)) {
        host.dataset.stillwindPart = id;
        host.dataset.stillwindOrder = String(p.order);
        if (link) {
          link.parentNode.insertBefore(host, link);
          link.remove();
          continue;
        }
        link = host;
      } else if (link) {
        continue;
      } else {
        link = document.createElement("link");
        link.rel = "stylesheet";
        link.href = p.href;
        link.dataset.stillwindPart = id;
        link.dataset.stillwindOrder = String(p.order);
        link.dataset.stillwindLoader = "";
      }
      const all = links();
      const tagged = all.filter((l) => l !== link && state.parts.has(l.dataset.stillwindPart));
      const next = tagged.find((l) => order(l) > p.order);
      const previous = tagged.findLast((l) => order(l) < p.order);
      const at = all.indexOf(link);
      if (at >= 0 && (!previous || all.indexOf(previous) < at) && (!next || at < all.indexOf(next))) {
        continue;
      }
      if (next) {
        next.parentNode.insertBefore(link, next);
      } else if (previous) {
        previous.parentNode.insertBefore(link, previous.nextSibling);
      } else if (at < 0) {
        head.append(link);
      }
    }
  };
  state.sync();
  if (!state.observer && typeof MutationObserver === "function") {
    state.observer = new MutationObserver(state.sync);
    state.observer.observe(document.head, { childList: true });
  }`;

/**
 * Associates emitted CSS with a chunk and loads its stylesheets in the browser.
 *
 * Split parts retain manifest order and relative-base URLs resolve against the chunk. Hosts can
 * request a loader for single emission when they do not deliver CSS from chunk metadata.
 *
 * @param project - Project with build output produced by `renderStart`.
 * @param name - Vite environment name, or `undefined` for `client`.
 * @param context - Build context that reads module dependencies and resolves emitted filenames.
 * @param code - Rendered JavaScript for the chunk.
 * @param chunk - Chunk whose modules select CSS parts and whose Vite metadata is updated.
 * @param loadSingleStylesheet - Loads single emission through a browser link. Defaults to false.
 * @returns JavaScript with a null map when a loader is needed, otherwise `null`.
 */
export function renderChunkStyles(
  project: ViteProject,
  name: string | undefined,
  context: Pick<Rollup.PluginContext, "getModuleInfo" | "getFileName">,
  code: string,
  chunk: Rollup.RenderedChunk,
  loadSingleStylesheet = false,
) {
  const { config, settings } = project;
  const { manifest, buildCss } = project.buildOutput(name);

  /**
   * Records a stylesheet in the chunk's Vite metadata, creating the metadata when absent.
   *
   * @param file - Emitted asset filename without the public base prefix.
   */
  const attachCss = (file: string) => {
    chunk.viteMetadata ??= {
      importedCss: new Set(),
      importedAssets: new Set(),
      __modules: new Set(),
    };
    chunk.viteMetadata.importedCss.add(file);
  };

  if (config.emission === "split" && manifest) {
    const roots = Object.keys(chunk.modules);
    if (chunk.facadeModuleId) {
      roots.push(chunk.facadeModuleId);
    }
    const ids = new Set(graphParts(project, name, context, manifest, roots).map((part) => part.id));
    const parts = manifest.parts
      .filter((part) => ids.has(part.id))
      .map((part) => ({
        ...part,
        order: manifest.parts.indexOf(part),
        relative: settings.publicBase === "./" || settings.publicBase === "",
        href:
          settings.publicBase === "./" || settings.publicBase === ""
            ? posix.relative(
                posix.dirname(chunk.fileName),
                part.href.slice(settings.publicBase.length),
              )
            : part.href,
      }));
    if (parts.length) {
      for (const part of manifest.parts.filter((part) => ids.has(part.id))) {
        attachCss(part.href.slice(settings.publicBase.length));
      }
      return {
        code: `${code}

/* Stillwind CSS Loader */
if (typeof document !== "undefined") {
  const state = (globalThis[Symbol.for(${JSON.stringify(`stillwind.split:${manifest.revision}`)})] ??= { parts: new Map() });
  for (const p of ${JSON.stringify(parts)}) {
    state.parts.set(p.id, {
      order: p.order,
      href: new URL(p.href, p.relative ? import.meta.url : document.baseURI).href,
    });
  }
  ${splitLinkSync}
  ${persistAcrossSwaps}
}
`,
        map: null,
      };
    }
  }
  if (buildCss) {
    const file = context.getFileName(buildCss);
    attachCss(file);
    if (!loadSingleStylesheet) {
      return null;
    }
    const relative = settings.publicBase === "./" || settings.publicBase === "";
    const href = relative
      ? posix.relative(posix.dirname(chunk.fileName), file)
      : settings.publicBase + file;
    return {
      code: `${code}

/* Stillwind CSS Loader */
if (typeof document !== "undefined") {
  const href = new URL(${JSON.stringify(href)}, ${relative ? "import.meta.url" : "document.baseURI"}).href;
  if (![...document.querySelectorAll('link[rel="stylesheet"]')].some((link) => link.href === href)) {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = href;
    link.dataset.stillwindLoader = "";
    document.head.append(link);
  }
  ${persistAcrossSwaps}
}
`,
      map: null,
    };
  }

  return null;
}

/**
 * Selects the split parts that the import graph of `roots` needs.
 *
 * @param project - Project whose environment records producer inputs and generated modules.
 * @param name - Vite environment name, or `undefined` for `client`.
 * @param context - Build context that reads module dependencies.
 * @param manifest - Split manifest of the application.
 * @param roots - Full Vite identities to start from.
 * @returns The parts of the producers that `graphModules` selects, in manifest order.
 */
export function graphParts(
  project: ViteProject,
  name: string | undefined,
  context: Pick<Rollup.PluginContext, "getModuleInfo">,
  manifest: StylesheetManifest,
  roots: Iterable<string>,
) {
  const ids = new Set(
    [...graphModules(project, name, context, roots)].flatMap((key) => manifest.modules[key] ?? []),
  );
  return manifest.parts.filter((part) => ids.has(part.id));
}

/**
 * Selects the manifest keys of the producers in the import graph of `roots`.
 *
 * The graph includes `roots` and every module that they import statically, directly or
 * indirectly. With `dynamic`, it also includes modules that they import dynamically. A producer
 * input, a module with Stillwind graph metadata, or a producer module adds the key of its compiler
 * identity. Modules in `detachedProducers` of the environment add none.
 *
 * @param project - Project whose environment records producer inputs and generated modules.
 * @param name - Vite environment name, or `undefined` for `client`.
 * @param context - Build context that reads module dependencies.
 * @param roots - Full Vite identities to start from.
 * @param dynamic - Whether to follow dynamic imports. Server rendering needs them when the page
 * awaits a dynamically imported module before it sends HTML, such as an Astro content collection
 * entry that `render()` loads. A browser chunk loads its dynamic imports with their own chunks.
 * @returns Manifest keys in graph order, without duplicates.
 */
export function graphModules(
  project: ViteProject,
  name: string | undefined,
  context: Pick<Rollup.PluginContext, "getModuleInfo">,
  roots: Iterable<string>,
  dynamic = false,
): Set<string> {
  const { inputs, moduleRegistry } = project;
  const graph = new Set(roots);
  for (const id of graph) {
    const info = context.getModuleInfo(id);
    for (const dependency of [
      ...(info?.importedIds ?? []),
      ...(dynamic ? (info?.dynamicallyImportedIds ?? []) : []),
    ]) {
      graph.add(dependency);
    }
  }
  const { detachedProducers } = project.environment(name);
  return new Set(
    [...graph].flatMap((id) => {
      if (detachedProducers.has(id)) {
        return [];
      }
      const moduleId =
        inputs(name).get(id)?.moduleId ??
        context.getModuleInfo(id)?.meta.stillwind?.moduleId ??
        (id.startsWith(producerPrefix)
          ? (() => {
              const entry = moduleRegistry(name).get(id);
              return entry?.kind === "producer" ? entry.moduleId : undefined;
            })()
          : undefined);
      return moduleId === undefined ? [] : [manifestKey(moduleId)];
    }),
  );
}
