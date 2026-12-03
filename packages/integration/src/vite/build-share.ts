import { readFile, writeFile } from "node:fs/promises";

import { moduleSourceMap } from "@stillwind/host";

import type { StylesheetManifest } from "./build.ts";

/**
 * Digits of the placeholder that server code embeds while the client build has not planned the
 * stylesheets. The placeholder is the JSON text of a number, so a minifier keeps it as a string
 * literal without escapes, and `JSON.parse` cannot be folded at build time.
 */
const placeholderDigits = "58201946738201947362";

/** Matches the placeholder string literal in any quote style. */
const placeholderPattern = new RegExp(`(["'\`])${placeholderDigits}\\1`, "g");

/** Public specifier of the module that exports the final stylesheet manifest. */
export const manifestSpecifier = "virtual:stillwind/manifest";

/** Resolved identity of the module that exports the final stylesheet manifest. */
export const manifestId = "\0stillwind:manifest";

/**
 * A producer that a server environment compiled, retained so that the client build can include
 * its styles.
 */
export interface ServerProducer {
  /** Full Vite identity, including any query. */
  id: string;
  /** Source text before Stillwind transformation. */
  code: string;
  /** Compiler module identity. */
  moduleId: string;
}

/**
 * State that the environments of one application build share in one process.
 *
 * The client environment plans and emits the stylesheets of the whole application. Server
 * environments record their producers for that plan and read the final manifest. Frameworks build
 * the environments in different orders: a server environment that renders before the client build
 * has started embeds a placeholder, and the client build replaces it in the written files.
 */
export class BuildShare {
  /** Environment names whose build started in this application build. */
  readonly started = new Set<string>();
  /** Producers of server environments, keyed by full Vite identity. */
  readonly serverProducers = new Map<string, ServerProducer>();
  /** Written server files that still contain the manifest placeholder. */
  readonly #pendingFiles = new Set<string>();
  readonly #done = Promise.withResolvers<StylesheetManifest | undefined>();
  /** Whether the client environment has planned the stylesheets. */
  finished = false;
  /** Final manifest, or `undefined` before the client plan or when the application has no styles. */
  manifest: StylesheetManifest | undefined;

  /**
   * Records the final manifest, resolves waiting server builds, and replaces the placeholder in
   * server files that were written before.
   *
   * @param manifest - Manifest of the client plan, or `undefined` when the application has no
   * document styles.
   * @returns A promise that resolves after the written files are updated.
   * @throws If a written file cannot be read or written.
   */
  async finish(manifest: StylesheetManifest | undefined): Promise<void> {
    this.finished = true;
    this.manifest = manifest;
    this.#done.resolve(manifest);
    const files = [...this.#pendingFiles];
    this.#pendingFiles.clear();
    await Promise.all(files.map((file) => replaceInFile(file, manifest)));
  }

  /**
   * Selects the manifest for server code that renders now.
   *
   * @returns The final manifest when the client has planned the stylesheets, a promise for it while
   * the client build runs, or `null` when the client build has not started. `null` asks the caller
   * to keep the placeholder.
   */
  manifestForServer(): Promise<StylesheetManifest | undefined> | null {
    if (this.finished || this.started.has("client")) {
      return this.#done.promise;
    }
    return null;
  }

  /**
   * Records a written server file that still contains the placeholder, or updates it at once when
   * the client plan has finished since the file was rendered.
   *
   * @param file - Absolute path of the written file.
   * @returns A promise that resolves after any immediate update.
   * @throws If an immediate update cannot read or write the file.
   */
  async written(file: string): Promise<void> {
    if (this.finished) {
      await replaceInFile(file, this.manifest);
    } else {
      this.#pendingFiles.add(file);
    }
  }
}

/** Shared state of the latest application build for each project root. */
const shares = new Map<string, BuildShare>();

/**
 * Joins the application build of a project when an environment build starts.
 *
 * A build of an environment name that already started in the current state begins a new
 * application build, as does a client build after the client plan has finished. SvelteKit 2 builds
 * the client in a nested `vite.build()` call with new plugin instances, so the state is kept per
 * process instead of per plugin instance.
 *
 * @param root - Absolute project root.
 * @param name - Name of the starting environment.
 * @returns The state that the environment shares with the other environments of its build.
 */
export function startBuildShare(root: string, name: string): BuildShare {
  let share = shares.get(root);
  if (!share || share.started.has(name) || (name === "client" && share.finished)) {
    share = new BuildShare();
    shares.set(root, share);
  }
  share.started.add(name);
  return share;
}

/**
 * Reads the shared state of the current application build of a project.
 *
 * @param root - Absolute project root.
 * @returns The state that `startBuildShare` created, or a new detached state when no environment
 * has started.
 */
export function buildShare(root: string): BuildShare {
  return shares.get(root) ?? new BuildShare();
}

/**
 * Generates the module that exports the final manifest.
 *
 * @param manifest - Final manifest to embed, `undefined` when the application has no document
 * styles, or `null` to embed the placeholder.
 * @returns JavaScript whose default export is the manifest, or `undefined` when no manifest exists
 * or the placeholder was never replaced.
 */
export function manifestModule(manifest: StylesheetManifest | undefined | null): string {
  const text =
    manifest === null ? JSON.stringify(placeholderDigits) : manifestLiteral(manifest ?? null);
  return `// Stillwind stylesheet manifest
const manifest = JSON.parse(${text});

export default manifest !== null && typeof manifest === "object" ? manifest : undefined;
`;
}

/**
 * Checks whether code contains the manifest placeholder.
 *
 * @param code - Rendered JavaScript.
 * @returns Whether `replaceManifest` would change the code.
 */
export function hasManifestPlaceholder(code: string): boolean {
  return code.includes(placeholderDigits);
}

/**
 * Replaces each manifest placeholder in rendered JavaScript.
 *
 * @param code - Rendered JavaScript that contains the placeholder.
 * @param fileName - Output file name that the source map names.
 * @param manifest - Final manifest, or `undefined` when the application has no document styles.
 * @returns The changed code and a map from it to `code`.
 */
export function replaceManifest(
  code: string,
  fileName: string,
  manifest: StylesheetManifest | undefined,
): { code: string; map: string } {
  const replacement = manifestLiteral(manifest ?? null);
  const edits: Parameters<typeof moduleSourceMap>[3][number][] = [];
  let output = "";
  let last = 0;
  for (const match of code.matchAll(placeholderPattern)) {
    output += code.slice(last, match.index);
    edits.push({
      originalStart: match.index,
      originalEnd: match.index + match[0].length,
      generatedStart: output.length,
      generatedEnd: output.length + replacement.length,
    });
    output += replacement;
    last = match.index + match[0].length;
  }
  output += code.slice(last);
  return {
    code: output,
    map: JSON.stringify(moduleSourceMap(code, output, fileName, edits, [], "")),
  };
}

/**
 * Serializes a manifest as a JavaScript string literal that contains its JSON text.
 *
 * @param manifest - Manifest, or `null` when none exists.
 * @returns A double-quoted string literal.
 */
function manifestLiteral(manifest: StylesheetManifest | null): string {
  return JSON.stringify(JSON.stringify(manifest));
}

/**
 * Replaces the placeholder in a written file.
 *
 * @param file - Absolute path of a file that the server build wrote.
 * @param manifest - Final manifest, or `undefined` when the application has no document styles.
 * @returns A promise that resolves after the file is written, or at once when it no longer contains
 * the placeholder.
 * @throws If the file cannot be read or written.
 */
async function replaceInFile(file: string, manifest: StylesheetManifest | undefined) {
  const code = await readFile(file, "utf8");
  if (hasManifestPlaceholder(code)) {
    await writeFile(file, code.replace(placeholderPattern, manifestLiteral(manifest ?? null)));
  }
}
