import { createHash } from "node:crypto";
import { join } from "node:path";

import { decodeCssSourceMap, finalizeCss } from "@stillwind/host";
import type { Plugin, Rollup } from "vite";

import { emitBuildCss, emitBuildResources } from "./build-assets.ts";
import {
  buildShare,
  hasManifestPlaceholder,
  replaceManifest,
  startBuildShare,
} from "./build-share.ts";
import { graphModules, renderChunkStyles } from "./chunk-styles.ts";
import { packStylesheet, partitionStylesheet } from "./emission.ts";
import { manifestKey, producerPrefix, projectionPrefix, runtimeId } from "./module-ids.ts";
import type { ViteProject } from "./project.ts";
import { resolveResources } from "./resources.ts";

/**
 * A production stylesheet manifest that preserves CSS part order and records each producer's
 * required parts.
 */
export interface StylesheetManifest {
  /** Serialized manifest schema version. Consumers must interpret this structure as version 2. */
  version: 2;
  /** SHA-256 fingerprint of the design system, original CSS, and producer artifacts. */
  revision: string;
  /**
   * Stylesheet occurrences in cascade order. Repeated payloads may share a URL but retain distinct
   * IDs.
   */
  parts: {
    /** Occurrence identity referenced by `modules`. Single emission uses `document`. */
    id: string;
    /** Public URL formed from the configured Vite base and emitted asset filename. */
    href: string;
  }[];
  /**
   * Source paths relative to the project root, without bundler queries, mapped to required part IDs
   * in manifest order, including shared and composed styles. Copies of one source file under
   * different queries share one key, whose parts are the union of the copies' parts.
   */
  modules: Record<string, string[]>;
}

/**
 * Production output settings that a framework integration selects.
 */
export interface BuildOptions {
  /**
   * Whether server chunks that contain producers list an empty marker stylesheet in their Vite
   * metadata. Defaults to true. SvelteKit loads the client stylesheets of a page eagerly only when
   * the server chunk of the page also lists CSS. Disable it for a framework that links the CSS of
   * server chunks itself, such as Astro.
   */
  serverStylesheetMarker?: boolean;
}

/**
 * Emitted CSS references and stylesheet metadata for one Vite environment.
 */
export interface BuildOutput {
  /** Bundler reference ID for the marker stylesheet of a server environment. */
  serverMarker?: string;
  /**
   * Bundler reference ID for the single document CSS asset. Split emission leaves this undefined.
   */
  buildCss?: string;
  /** Manifest for emitted document styles. Undefined until a build has emitted Stillwind CSS. */
  manifest?: StylesheetManifest;
}

/**
 * Creates production hooks that emit complete document CSS and associate it with rendered chunks.
 *
 * The client environment plans the stylesheets of the whole application, including the producers
 * that server environments of the same build have recorded. Server environments emit no
 * stylesheets and receive the client manifest through `virtual:stillwind/manifest`.
 *
 * @param project - Project whose compiler hooks collect producers and initialize environment
 * settings.
 * @param options - Production output settings of the framework.
 * @returns Hooks that join the shared application build, emit stylesheets at render start,
 * associate CSS with rendered chunks, and insert the final manifest into server output.
 */
export function buildHooks(
  project: ViteProject,
  options: BuildOptions = {},
): Pick<Plugin, "buildStart" | "renderStart" | "renderChunk" | "writeBundle"> {
  const { config, settings, inputs, cssForBrowser, documentPlan, compile } = project;

  return {
    /**
     * Joins the application build that the environments of this project share in the process.
     */
    buildStart() {
      if (!settings.watching) {
        startBuildShare(settings.projectRoot, this.environment?.name ?? "client");
      }
    },
    /**
     * Recovers cached producers from the completed graph. The client environment then emits CSS,
     * resources, and the manifest. A server environment records its producers for the client plan.
     *
     * The Vite hook context must expose the completed module graph. Recovered inputs include lazy
     * modules before the stylesheet receives complete coverage.
     *
     * @returns A promise that resolves after build output is stored, or immediately for development.
     * @throws If compilation, planning, or the update of earlier server output fails.
     */
    async renderStart() {
      if (settings.watching) {
        return;
      }
      const name = this.environment?.name ?? "client";
      const share = buildShare(settings.projectRoot);
      // The final graph includes lazy modules and cached transforms. Recover inputs
      // from graph metadata before making a complete-coverage claim.
      for (const id of this.getModuleIds()) {
        const metadata = this.getModuleInfo(id)?.meta.stillwind;
        if (metadata?.input !== undefined && !inputs(name).has(metadata.id ?? id)) {
          await compile(name, metadata.input, metadata.id ?? id, this);
        }
        if (metadata?.projection) {
          await project.environment(name).markProjection(metadata.id ?? id);
        }
      }
      if (name !== "client") {
        const missing = new Set<string>();
        for (const input of inputs(name).values()) {
          if (input.manual) {
            continue;
          }
          share.serverProducers.set(input.id, {
            id: input.id,
            code: input.code,
            moduleId: input.moduleId,
          });
          if (
            share.finished &&
            !share.manifest?.modules[manifestKey(input.moduleId)] &&
            !input.projection
          ) {
            missing.add(manifestKey(input.moduleId));
          }
        }
        if (missing.size) {
          this.warn(
            `The client build planned the Stillwind stylesheets before the ${name} environment ` +
              `found these producers, so their styles are missing: ${[...missing].join(", ")}. ` +
              "Import them from client code, or import their `?stillwind.css` projection.",
          );
        }
        const output: BuildOutput = {};
        if (
          options.serverStylesheetMarker !== false &&
          [...inputs(name).values()].some((input) => !input.manual)
        ) {
          output.serverMarker = this.emitFile({
            type: "asset",
            fileName: `${settings.assetsDirectory}/stillwind-server.css`,
            source:
              "/* Stillwind marks server chunks that render styles. The client build emits the styles. */\n",
          });
        }
        project.setBuildOutput(name, output);
        return;
      }
      const clientModules = new Set([...inputs(name).values()].map((input) => input.moduleId));
      let serverProducers = 0;
      for (const producer of share.serverProducers.values()) {
        if (!clientModules.has(producer.moduleId)) {
          clientModules.add(producer.moduleId);
          await compile(name, producer.code, producer.id, this);
          serverProducers++;
        }
      }
      const plan = await documentPlan(name, this, true);
      if (
        serverProducers === 0 &&
        ![...this.getModuleIds()].some(
          (id) =>
            id === runtimeId || id.startsWith(producerPrefix) || id.startsWith(projectionPrefix),
        )
      ) {
        await share.finish(undefined);
        return;
      }
      const replacements = await emitBuildResources(
        this,
        plan.originalCss,
        plan.resources,
        settings.assetsDirectory,
      );
      const css = resolveResources(plan.originalCss, replacements);
      /**
       * Emits a stylesheet using this build's environment, asset directory, and map settings.
       *
       * @param text - Final CSS with resource placeholders replaced.
       * @param sourceMap - Optional serialized map for the final CSS.
       * @returns The bundler's reference for the emitted asset.
       */
      const emitCss = (text: string, sourceMap?: string) =>
        emitBuildCss(project, name, this, text, sourceMap);
      /**
       * Builds the stylesheet URL recorded in the document manifest.
       *
       * @param reference - Asset reference already issued by this build context.
       * @returns The emitted filename prefixed by the configured public base.
       */
      const href = (reference: string) => settings.publicBase + this.getFileName(reference);
      // The analysis revision of a producer covers file numbers, which the compiler assigns in
      // load order. Concurrent loading changes that order between builds of the same sources.
      const producers = plan.producers.map(({ analysisRevision: _, ...producer }) => producer);
      const revision = createHash("sha256")
        .update(plan.designSystem)
        .update("\0")
        .update(plan.originalCss)
        .update(JSON.stringify(plan.banners))
        .update("\0")
        .update(JSON.stringify(producers))
        .update("\0")
        .digest("hex");
      /**
       * Adds the parts of a producer to its manifest key, keeping manifest order.
       *
       * @param modules - Manifest entries collected so far.
       * @param module - Compiler module identity of the producer.
       * @param parts - Part IDs that the producer needs, in manifest order.
       * @param order - Manifest positions of all part IDs.
       */
      const addModule = (
        modules: Record<string, string[]>,
        module: string,
        parts: string[],
        order: ReadonlyMap<string, number>,
      ) => {
        const key = manifestKey(module);
        modules[key] = [...new Set([...(modules[key] ?? []), ...parts])].sort(
          (left, right) => order.get(left)! - order.get(right)!,
        );
      };
      const output: BuildOutput = {};
      if (config.emission !== "split") {
        const mapped = settings.sourceMaps
          ? decodeCssSourceMap(
              cssForBrowser(
                name,
                {
                  css: plan.originalCss,
                  sourceMap: plan.sourceMap,
                  banners: plan.banners,
                },
                replacements,
              ),
            )
          : undefined;
        output.buildCss = await emitCss(
          mapped?.code ??
            finalizeCss({
              css,
              banners: plan.banners,
            }),
          mapped?.map ? JSON.stringify(mapped.map) : undefined,
        );
        const modules: Record<string, string[]> = {};
        const order = new Map([["document", 0]]);
        for (const producer of plan.producers) {
          addModule(modules, producer.module, ["document"], order);
        }
        output.manifest = {
          version: 2,
          revision,
          parts: [
            {
              id: "document",
              href: href(output.buildCss),
            },
          ],
          modules,
        };
      } else {
        const partitions = partitionStylesheet(plan.rawParts);
        const dependencies = new Map(
          [...inputs(name).values()].map((input) => [input.moduleId, input.dependencies]),
        );
        // Partition indices that each producer needs, and that each manifest key needs.
        const needs = new Map<string, number[]>();
        const keyNeeds = new Map<string, Set<number>>();
        for (const producer of plan.producers) {
          const closure = new Set([producer.module]);
          for (const module of closure) {
            for (const dependency of dependencies.get(module) ?? []) {
              closure.add(dependency);
            }
          }
          const indices = partitions.flatMap((partition, index) =>
            partition.producers.length === 0 ||
            partition.producers.some((owner) => closure.has(owner))
              ? [index]
              : [],
          );
          needs.set(producer.module, indices);
          const key = manifestKey(producer.module);
          keyNeeds.set(key, new Set([...(keyNeeds.get(key) ?? []), ...indices]));
        }
        const grouped = packStylesheet(partitions, loadSignatures(project, name, this, keyNeeds));
        const references = new Map<string, string>();
        const parts: {
          /** Occurrence identity preserving partition position even when content shares an asset. */
          id: string;
          /** Public URL of the emitted partition asset. */
          href: string;
        }[] = [];
        for (const [index, part] of grouped.parts.entries()) {
          let reference = references.get(part.key);
          if (!reference) {
            const mapped = settings.sourceMaps
              ? decodeCssSourceMap(cssForBrowser(name, part, replacements))
              : undefined;
            references.set(
              part.key,
              (reference = await emitCss(
                mapped?.code ??
                  finalizeCss({
                    css: resolveResources(part.css, replacements),
                    banners: part.banners,
                  }),
                mapped?.map ? JSON.stringify(mapped.map) : undefined,
              )),
            );
          }
          parts.push({
            id: `${index}:${part.key}`,
            href: href(reference),
          });
        }
        const order = new Map(parts.map((part, index) => [part.id, index]));
        const modules: Record<string, string[]> = {};
        for (const producer of plan.producers) {
          addModule(
            modules,
            producer.module,
            needs.get(producer.module)!.map((index) => parts[grouped.positions[index]!]!.id),
            order,
          );
        }
        output.manifest = {
          version: 2,
          revision,
          parts,
          modules,
        };
      }
      project.setBuildOutput(name, output);
      this.emitFile({
        type: "asset",
        fileName: "stillwind-manifest.json",
        source: JSON.stringify(output.manifest, null, 2),
      });
      await share.finish(output.manifest);
    },
    /**
     * Adds CSS metadata or a split stylesheet loader to a rendered client chunk, and inserts the
     * final manifest where the chunk embeds `virtual:stillwind/manifest`.
     *
     * A server chunk waits for the manifest while the client build runs. When the client build has
     * not started, the chunk keeps the placeholder, which the client build replaces in the written
     * file.
     *
     * @param code - Rendered JavaScript for this chunk.
     * @param chunk - Chunk metadata, updated with the selected CSS files.
     * @returns Rewritten code with a map or a null map, or `null` when nothing changes.
     */
    async renderChunk(code, chunk) {
      const name = this.environment?.name ?? "client";
      let result: { code: string; map: string | null } | null = null;
      if (name === "client") {
        result = renderChunkStyles(project, name, this, code, chunk);
      } else {
        const { serverMarker } = project.buildOutput(name);
        const roots = [...Object.keys(chunk.modules), chunk.facadeModuleId ?? ""];
        if (serverMarker && graphModules(project, name, this, roots).size) {
          chunk.viteMetadata ??= {
            importedCss: new Set(),
            importedAssets: new Set(),
            __modules: new Set(),
          };
          chunk.viteMetadata.importedCss.add(this.getFileName(serverMarker));
        }
      }
      const current = result?.code ?? code;
      if (settings.watching || !hasManifestPlaceholder(current)) {
        return result;
      }
      const share = buildShare(settings.projectRoot);
      const pending = share.manifestForServer();
      if (!pending) {
        return result;
      }
      const replaced = replaceManifest(current, chunk.fileName, await pending);
      // A loader appended after the chunk code does not move earlier positions, so the map of
      // the replacement also describes the code with the loader.
      return {
        code: replaced.code,
        map: replaced.map,
      };
    },
    /**
     * Records written server files that still contain the manifest placeholder, so that the client
     * build can replace it.
     *
     * @param options - Output options that name the written directory or file.
     * @param bundle - Written chunks and assets.
     * @returns A promise that resolves after any file that can be updated already is updated.
     * @throws If an immediate update cannot read or write a file.
     */
    async writeBundle(options, bundle) {
      if (settings.watching) {
        return;
      }
      const share = buildShare(settings.projectRoot);
      const directory = options.dir ?? (options.file ? join(options.file, "..") : undefined);
      if (!directory) {
        return;
      }
      for (const item of Object.values(bundle)) {
        if (item.type === "chunk" && hasManifestPlaceholder(item.code)) {
          await share.written(join(directory, item.fileName));
        }
      }
    },
  };
}

/**
 * Describes for each partition the client entries whose loads select it.
 *
 * A static entry loads its static import graph on each page that runs it, so a partition that a
 * static entry selects is described by the static entries that select it. Other partitions are
 * described by the dynamically imported modules that select them. A dynamic import that more than
 * one module reaches can then load a group member whose other members it does not need.
 *
 * @param project - Project whose environment records producer inputs and generated modules.
 * @param name - Vite environment name, or `undefined` for `client`.
 * @param context - Build context after module parsing, with the complete module graph.
 * @param needs - Manifest keys mapped to the partition indices that they need.
 * @returns A function for `packStylesheet` that returns `undefined` for partitions that no
 * entry selects, such as partitions of producers that only server code imports.
 */
function loadSignatures(
  project: ViteProject,
  name: string | undefined,
  context: Pick<Rollup.PluginContext, "getModuleIds" | "getModuleInfo">,
  needs: ReadonlyMap<string, ReadonlySet<number>>,
) {
  const staticEntries: string[] = [];
  const dynamicEntries = new Set<string>();
  for (const id of context.getModuleIds()) {
    const info = context.getModuleInfo(id);
    if (info?.isEntry) {
      staticEntries.push(id);
    }
    for (const dependency of info?.dynamicallyImportedIds ?? []) {
      dynamicEntries.add(dependency);
    }
  }
  /**
   * Maps each partition index to the positions of the entries that select it.
   *
   * @param entries - Module IDs whose static import graphs are loads.
   * @returns Entry positions in ascending order for each selected partition index.
   */
  const selections = (entries: readonly string[]) => {
    const selected = new Map<number, number[]>();
    for (const [position, entry] of entries.entries()) {
      const indices = new Set<number>();
      for (const key of graphModules(project, name, context, [entry])) {
        for (const index of needs.get(key) ?? []) {
          indices.add(index);
        }
      }
      for (const index of indices) {
        selected.set(index, [...(selected.get(index) ?? []), position]);
      }
    }
    return selected;
  };
  const byStatic = selections(staticEntries);
  const statics = new Set(staticEntries);
  const byDynamic = selections([...dynamicEntries].filter((id) => !statics.has(id)));
  return (index: number) => {
    const entries = byStatic.get(index);
    if (entries) {
      return `s${entries.join(",")}`;
    }
    const dynamic = byDynamic.get(index);
    return dynamic ? `d${dynamic.join(",")}` : undefined;
  };
}
