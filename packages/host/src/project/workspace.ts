import { statSync } from "node:fs";
import { readdir, readFile, rm } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { captureProjectConfig, type CapturedProjectConfig } from "@stillwind/config";
import { loadConfiguration } from "@stillwind/config/node";
import { fingerprint } from "@stillwind/native";
import { minimatch } from "minimatch";
import { glob } from "tinyglobby";

import { cleanModuleId } from "../compilation/index.ts";
import { sourceKey } from "../compilation/project.ts";
import { isStylesheet } from "../css/index.ts";
import type {
  DesignSystemRequest,
  DesignSystemResult,
  EditorRequest,
  EditorResult,
} from "../editor/index.ts";
import { sameFile } from "./analysis/host.ts";
import {
  AnalysisProject,
  type AnalysisCacheOptions,
  type AnalysisResult,
} from "./analysis/project.ts";
import { createFileSystemAnalysisHost } from "./filesystem.ts";

/** A project's configuration and results, retained independently when scopes overlap. */
export interface WorkspaceProject {
  /** Evaluated project settings. Relative root and scope globs use configFile's directory and host root. */
  readonly config: CapturedProjectConfig;
  /** Absolute path of the configuration that owns this project. */
  readonly configFile: string;
  /** Owned analysis state. Buffers outside this project's target scope can still be dependencies. */
  readonly analysis: AnalysisProject;
}

/** Analysis results for one explicitly enumerated target in one project. */
export interface WorkspaceResult {
  /** Zero-based index into the workspace's projects array. */
  project: number;
  /** Absolute configuration path used to group this result. */
  config: string;
  /** Captured result whose reports have been filtered to this project's configured scope. */
  result: AnalysisResult;
}

/**
 * Recognizes a declaration file that a target glob such as `*.ts` selects by accident. Other files
 * that the host cannot analyze stay in scope, so their analysis reports the wrong `files` entry.
 *
 * @param project - Project whose host decides what it can analyze.
 * @param file - Absolute file path.
 * @returns Whether the file is a declaration file that the host cannot analyze.
 */
function skipsDeclaration(project: WorkspaceProject, file: string): boolean {
  return /.d.[cm]?ts$/i.test(file) && !project.analysis.host.supports(file);
}

/** Owns every project in one evaluated configuration and keeps overlapping scopes independent. */
export class AnalysisWorkspace {
  /** Absolute paths with open buffers, including paths outside the configured target globs. */
  readonly #openDocuments = new Set<string>();
  /** Configuration files and imports whose changes require reopening this workspace. */
  readonly #configurationDependencies: readonly string[];
  /**
   * Size and modification time of each file at the last {@link recordReads} call, keyed by path. A
   * missing file has the stamp `missing`. A file that changed during the recorded work has the
   * stamp `unknown`, which no file matches. Undefined before the first call.
   */
  #stamps?: Map<string, string>;
  /** Cache file of each project, in project order, when the workspace keeps results between runs. */
  readonly #caches?: readonly AnalysisCacheOptions[] | undefined;
  /** Absolute path evaluated when this workspace opened. Reopen the workspace to apply configuration changes. */
  readonly configFile: string;
  /** Fixed project records in configuration order. Each analysis service owns mutable state. */
  readonly projects: readonly WorkspaceProject[];

  /**
   * Retains the evaluated configuration and takes ownership of its initialized projects.
   *
   * @param configFile - Absolute configuration path.
   * @param projects - Successfully opened hosts in configuration order.
   * @param dependencies - Absolute configuration and import paths recorded during evaluation.
   * @param caches - Cache file of each project, or undefined to analyze every target each time.
   */
  private constructor(
    configFile: string,
    projects: WorkspaceProject[],
    dependencies: readonly string[],
    caches?: readonly AnalysisCacheOptions[],
  ) {
    this.configFile = configFile;
    this.projects = projects;
    this.#configurationDependencies = dependencies;
    this.#caches = caches;
  }

  /**
   * Evaluates configuration and opens every project, closing earlier hosts if initialization fails.
   *
   * @param configFile - Trusted configuration path. Relative paths use the process working directory.
   * @param options - Whether {@link lint} and {@link prepare} keep results between runs.
   * @returns A workspace that owns its project hosts. Close it when replacing the configuration.
   * @throws If configuration evaluation or project initialization fails.
   */
  static async open(
    configFile: string,
    options: {
      /**
       * Keeps the results of {@link lint} and {@link prepare} in
       * `node_modules/.cache/stillwind` beside the configuration, and reuses a result while the
       * configuration, the shared inputs, and the sources that the target reads stay unchanged.
       * A reused result has a reduced graph, as `AnalysisProject.analyzeAll` describes. Use it
       * only when files do not change during the analysis.
       */
      cache?: boolean | undefined;
    } = {},
  ): Promise<AnalysisWorkspace> {
    configFile = path.resolve(configFile);
    const { config, dependencies } = await loadConfiguration(configFile);
    const projects: WorkspaceProject[] = [];
    try {
      for (const supplied of config.projects) {
        const project = captureProjectConfig(supplied);
        const host = createFileSystemAnalysisHost(project, path.dirname(configFile));
        projects.push({
          config: project,
          configFile,
          analysis: new AnalysisProject(host),
        });
      }
      const caches = options.cache
        ? await cacheOptions(configFile, dependencies, projects.length)
        : undefined;
      return new AnalysisWorkspace(configFile, projects, dependencies, caches);
    } catch (error) {
      await Promise.allSettled(projects.map((project) => project.analysis.close()));
      throw error;
    }
  }

  /**
   * Matches target scope independently of whether the source exists on disk.
   *
   * @param project - Project whose root, include globs, and exclusions define membership.
   * @param file - Absolute file path to test.
   * @returns Whether the path matches files without matching excludes, node_modules, or .git. A
   * declaration file that the host cannot analyze is outside the scope.
   * Dependency traversal does not use this filter.
   */
  includes(project: WorkspaceProject, file: string): boolean {
    const name = path.relative(project.analysis.host.root, file).replaceAll("\\", "/");
    /**
     * Matches this project-relative path, including dotfiles.
     * @param pattern - Include or exclude glob interpreted by minimatch.
     * @returns Whether the normalized path matches the pattern.
     */
    const matches = (pattern: string) =>
      minimatch(name, pattern, {
        dot: true,
      });
    return (
      !skipsDeclaration(project, file) &&
      project.config.files.some(matches) &&
      !["**/node_modules/**", "**/.git/**", ...(project.config.exclude ?? [])].some(matches)
    );
  }

  /**
   * Checks whether the project lints a stylesheet. Loading the project's CSS graph decides it.
   *
   * @param project - Project whose CSS graph lists its linted stylesheets.
   * @param file - Absolute file path to test.
   * @param editor - When false (the default), requires the original CSS graph to load successfully.
   * When true, retries a failed load with recovered definitions so completion, hover, and colors
   * can still identify stylesheet membership while the CSS is incomplete.
   * @returns Whether the file is the CSS entry or an imported file that the CSS host marks for
   * lint. Returns false for other extensions or when the selected loading mode fails. Ordinary
   * script analysis reports CSS loading failures.
   */
  async lintsStylesheet(project: WorkspaceProject, file: string, editor = false): Promise<boolean> {
    if (!isStylesheet(file)) {
      return false;
    }
    const sources = await project.analysis.stylesheets(editor).catch(() => []);
    return sources.some((source) => sameFile(source, file));
  }

  /**
   * Enumerates existing target files independently of dependency traversal.
   *
   * @param project - Project whose files and excludes globs are relative to its host root.
   * @param patterns - Optional additional include globs relative to the same root. An empty list
   * adds no filtering. These patterns cannot expand the configured scope.
   * @param options - Target kinds to add to the configured script targets.
   * @returns Sorted absolute target paths. Unsaved files absent from disk are not enumerated.
   * @throws If filesystem enumeration fails.
   */
  async targets(
    project: WorkspaceProject,
    patterns?: string[],
    options: {
      /** Adds the stylesheets that the project lints, as {@link lintsStylesheet} selects them. */
      stylesheets?: boolean | undefined;
    } = {},
  ): Promise<string[]> {
    const filters = patterns?.map((pattern) => {
      if (path.isAbsolute(pattern)) {
        return {
          file: path.normalize(pattern),
        };
      }
      return {
        pattern: pattern.replace(/^(\.\/)+/, ""),
      };
    });
    const files = (
      await glob(project.config.files, {
        cwd: project.analysis.host.root,
        absolute: true,
        onlyFiles: true,
        dot: true,
        ignore: ["**/node_modules/**", "**/.git/**", ...(project.config.exclude ?? [])],
      })
    ).filter((file) => !skipsDeclaration(project, file));
    if (options.stylesheets) {
      files.push(...(await project.analysis.stylesheets().catch(() => [])));
    }
    const distinct = new Map<string, string>();
    for (const file of files) {
      const key = sourceKey(path.resolve(file));
      if (!distinct.has(key)) {
        distinct.set(key, file);
      }
    }
    return [...distinct.values()]
      .filter(
        (file) =>
          !filters?.length ||
          filters.some((filter) =>
            filter.file !== undefined
              ? path.normalize(file) === filter.file
              : minimatch(
                  path.relative(project.analysis.host.root, file).replaceAll("\\", "/"),
                  filter.pattern!,
                  {
                    dot: true,
                  },
                ),
          ),
      )
      .sort();
  }

  /**
   * Answers a question about the design system of each project.
   *
   * @param request - Theme, utility, or variant request.
   * @returns Answers in configuration order.
   * @throws If CSS loading or a plugin fails in any project.
   */
  async designSystem(request: DesignSystemRequest): Promise<
    {
      /** Zero-based index into the configured projects. */
      project: number;
      /** Answer from that project's design system. */
      result: DesignSystemResult;
    }[]
  > {
    const answers = await Promise.all(
      this.projects.map((project) => project.analysis.designSystem(request)),
    );
    return answers.flatMap((result, project) => (result ? [{ project, result }] : []));
  }

  /**
   * Keeps editor answers separate when several projects include the same target.
   *
   * @param file - Absolute target path used for independent scope checks.
   * @param request - Operation in the original document's UTF-16 coordinates.
   * @param signal - Optional cancellation forwarded to each project's queued query.
   * @returns Available answers in configuration order, including overlapping project memberships.
   * CSS membership checks allow recovered definitions when the original graph cannot load.
   * Plugin path completion and links also accept CSS files inside a project's root.
   * @throws If a project's editor query fails.
   */
  async query(
    file: string,
    request: EditorRequest,
    signal?: AbortSignal,
  ): Promise<
    {
      /** Zero-based index into the configured projects. */
      project: number;
      /** Absolute configuration path that owns this project. */
      config: string;
      /** Answer tied to the captured original source and design system. */
      result: EditorResult;
    }[]
  > {
    const results: {
      /** Zero-based index into the configured projects. */
      project: number;
      /** Absolute configuration path that owns this project. */
      config: string;
      /** Answer tied to the captured original source and design system. */
      result: EditorResult;
    }[] = [];
    for (const [index, project] of this.projects.entries()) {
      const relative = path.relative(project.analysis.host.root, file);
      const navigation =
        isStylesheet(file) &&
        ["completion", "resolve", "links"].includes(request.kind) &&
        relative !== ".." &&
        !relative.startsWith(`..${path.sep}`) &&
        !path.isAbsolute(relative);
      if (
        !this.includes(project, file) &&
        !navigation &&
        !(await this.lintsStylesheet(project, file, true))
      ) {
        continue;
      }
      const result = await project.analysis.query(file, request, signal);
      if (result) {
        results.push({
          project: index,
          config: project.configFile,
          result,
        });
      }
    }
    return results;
  }

  /**
   * Updates all hosts because an open file can be a dependency outside their target scope.
   *
   * @param file - File path resolved by each project from the process working directory if relative.
   * @param source - Complete unsaved document text.
   * @param version - Increasing safe integer for the open buffer. Identical repeated updates have no effect.
   * @throws If a project rejects the version. Updates already applied to earlier projects are retained.
   */
  update(file: string, source: string, version: number): void {
    for (const project of this.projects) {
      project.analysis.update(file, source, version);
    }
    this.#openDocuments.add(path.resolve(file));
  }

  /**
   * Removes a buffer from every project so later reads use its source provider.
   *
   * @param file - File path resolved in the same way as update. Unknown buffers have no effect.
   */
  closeDocument(file: string): void {
    this.#openDocuments.delete(path.resolve(file));
    for (const project of this.projects) {
      project.analysis.closeDocument(file);
    }
  }

  /**
   * Checks whether a change to a file requires a new workspace.
   *
   * @param file - Changed file path.
   * @param reads - Result of `AnalysisProject.reads` for each project, in project order.
   * @returns True for a configuration dependency, and for a tsconfig or package.json that a project
   * read or that lies directly in a project root. Module resolution can read these files without
   * recording them, so the project root is checked as well.
   */
  #reopens(file: string, reads: readonly ReadonlySet<string>[]): boolean {
    if (this.#configurationDependencies.some((dependency) => sameFile(dependency, file))) {
      return true;
    }
    return (
      /(?:^|[/\\])(?:tsconfig(?:\.[^/\\]+)?\.json|package\.json)$/.test(file) &&
      this.projects.some(
        (project, index) =>
          reads[index].has(sourceKey(file)) ||
          sameFile(path.dirname(path.resolve(file)), project.analysis.host.root),
      )
    );
  }

  /**
   * Checks whether the disk content of a file can change a project's analysis.
   *
   * @param index - Project index.
   * @param file - Changed file path.
   * @param reads - Result of `AnalysisProject.reads` for each project, in project order.
   * @param existing - Whether the file existed before the change.
   * @returns True when the file has no open buffer and the project read it or its target scope
   * contains it. Scope membership covers a new file, which can change import resolution. An
   * existing file that the project neither read nor tried to load is not stale.
   */
  #stale(
    index: number,
    file: string,
    reads: readonly ReadonlySet<string>[],
    existing: boolean,
  ): boolean {
    if ([...this.#openDocuments].some((open) => sameFile(open, file))) {
      return false;
    }
    if (reads[index].has(sourceKey(file))) {
      return true;
    }
    const { loads } = this.projects[index].analysis.host;
    if (existing && loads) {
      return [...loads].some((id) => sameFile(cleanModuleId(id), file));
    }
    return this.includes(this.projects[index], path.resolve(file));
  }

  /**
   * Checks whether file changes can change this workspace's results, without changing any state.
   * Analysis cannot depend on a file that it never read and that lies outside every target scope.
   *
   * @param files - File paths reported by a watch notification. Relative paths use the working
   * directory.
   * @param existing - The files whose content changed and that existed before the change, in the
   * spelling of `files`. Omission treats every file as possibly new.
   * @returns Whether `refresh` would request reopening or invalidate a project for these files.
   */
  affects(files: readonly string[], existing: readonly string[] = []): boolean {
    const reads = this.projects.map((project) => project.analysis.reads());
    return files.some(
      (file) =>
        this.#reopens(file, reads) ||
        this.projects.some((_, i) => this.#stale(i, file, reads, existing.includes(file))),
    );
  }

  /**
   * Checks whether save or watch notifications need a new workspace, and invalidates each project
   * that a change to a closed file can affect.
   *
   * @param files - File paths reported by the notification. Relative paths use the working directory.
   * @param existing - The files that existed before the change, as {@link affects} takes them.
   * @returns False when the workspace must reopen, which leaves projects unchanged. Otherwise
   * returns true. This method does not read file contents or reopen projects.
   */
  refresh(files: readonly string[], existing: readonly string[] = []): boolean {
    const reads = this.projects.map((project) => project.analysis.reads());
    if (files.some((file) => this.#reopens(file, reads))) {
      return false;
    }
    for (const [index, project] of this.projects.entries()) {
      project.analysis.refreshFiles(
        files
          .filter((file) => this.#stale(index, file, reads, existing.includes(file)))
          .map((file) => path.resolve(file)),
      );
    }
    return true;
  }

  /**
   * Records the disk state of every file that this workspace has read, for a later
   * {@link refreshFromDisk} call. Open buffers do not affect the recorded state.
   *
   * @param since - `Date.now()` before the first read of the recorded work. A file that was modified
   * after that time counts as changed in the next check, because the work may have read either text.
   */
  recordReads(since: number): void {
    // Some filesystems store modification times that lag behind the clock.
    const limit = since - 100;
    const files = new Set(
      [
        ...this.#configurationDependencies,
        ...this.projects.flatMap((project) => [
          ...["tsconfig.json", "package.json"].map((name) =>
            path.join(project.analysis.host.root, name),
          ),
          ...project.analysis.reads(),
          ...(project.analysis.host.loads ?? []),
        ]),
      ].map(cleanModuleId),
    );
    const previous = this.#stamps;
    this.#stamps = new Map(
      [...files].map((file) => [
        file,
        // The recorded state of a file that this work did not read again still applies.
        previous?.get(file) ?? fileStamp(file, limit),
      ]),
    );
  }

  /**
   * Finds the files that changed on disk since {@link recordReads} and applies the changes as
   * {@link refresh} does. The check covers the files that the configuration imports, but not other
   * inputs of the configuration, such as files that match a glob in `projects`.
   *
   * @returns False when the workspace must reopen, which includes a workspace without recorded
   * reads. Otherwise, later analyses use the current files.
   */
  refreshFromDisk(): boolean {
    const stamps = this.#stamps;
    if (!stamps) {
      return false;
    }
    const changed = [...stamps].flatMap(([file, stamp]) =>
      fileStamp(file) === stamp ? [] : [file],
    );
    if (changed.length === 0) {
      return true;
    }
    for (const file of changed) {
      stamps.delete(file);
    }
    return this.refresh(changed);
  }

  /**
   * Advances every project revision and requests CSS and resolver cache refresh before its next analysis.
   */
  invalidate(): void {
    for (const project of this.projects) {
      project.analysis.invalidate();
    }
  }

  /**
   * Analyzes a target separately in every matching project and filters reports to each scope.
   * A project matches a script target in its configured scope and a stylesheet that it lints.
   *
   * @param file - Absolute target path. The file need not exist on disk when an open buffer supplies it.
   * @param signal - Optional cancellation checked by each project's queued analysis.
   * @returns Results in project order, or an empty list when no project includes the target.
   * Dependency information remains available even when its reports lie outside the target scope.
   */
  async analyze(file: string, signal?: AbortSignal): Promise<WorkspaceResult[]> {
    const results: WorkspaceResult[] = [];
    for (const [index, project] of this.projects.entries()) {
      if (this.includes(project, file) || (await this.lintsStylesheet(project, file))) {
        results.push({
          project: index,
          config: project.configFile,
          result: this.scopedResult(project, await project.analysis.analyze(file, signal)),
        });
      }
    }
    return results;
  }

  /**
   * Analyzes every selected target, including files unreachable from an application entry, and
   * every stylesheet that a project lints.
   *
   * @param patterns - Optional additional globs relative to each project's root. Empty or omitted
   * filters check every configured target.
   * @param projects - Optional zero-based project indices to analyze. Omission analyzes every
   * project. Indices that no project has are ignored.
   * @returns Scoped results in project order, then sorted target order. Overlapping memberships remain separate.
   * @throws If target enumeration fails. Analysis failures are represented in individual results.
   */
  async lint(patterns?: string[], projects?: readonly number[]): Promise<WorkspaceResult[]> {
    const results: WorkspaceResult[] = [];
    for (const [index, project] of this.projects.entries()) {
      if (projects && !projects.includes(index)) {
        continue;
      }
      const files = await this.targets(project, patterns, { stylesheets: true });
      for (const result of await project.analysis.analyzeAll(files, {
        cache: this.#caches?.[index],
      })) {
        results.push({
          project: index,
          config: project.configFile,
          result: this.scopedResult(project, result),
        });
      }
    }
    return results;
  }

  /**
   * Prepares and analyzes targets together in each project that includes them. Later
   * {@link analyze} calls for these targets return the results until a buffer changes.
   *
   * @param files - Absolute target paths. Files outside a project's target globs are skipped.
   * @returns Completion of preparation. Each target's analysis reports its own source failures.
   */
  async prepare(files: readonly string[]): Promise<void> {
    for (const [index, project] of this.projects.entries()) {
      await project.analysis.analyzeAll(
        files.filter((file) => this.includes(project, file)),
        {
          cache: this.#caches?.[index],
        },
      );
    }
  }

  /**
   * Keeps dependency context while filtering findings from known sources to the project's target scope.
   *
   * @param project - Project whose host and globs identify owned source documents.
   * @param result - Captured analysis with original document URIs.
   * @returns A copy with filtered reports. Reports for unknown source documents remain available.
   * @throws If a file URI in a report cannot be converted to a path.
   */
  private scopedResult(project: WorkspaceProject, result: AnalysisResult): AnalysisResult {
    return {
      ...result,
      reports: result.reports.filter((report) => {
        const uri = report.primary.location.uri;
        if (uri.startsWith("file:")) {
          const file = fileURLToPath(uri);
          if (project.analysis.host.supports(file)) {
            return this.includes(project, file);
          }
        }
        const source = result.graph?.sources.find((source) => source.document.uri === uri);
        if (!source) {
          return true;
        }
        const file = uri.startsWith("file:") ? fileURLToPath(uri) : source.resolverId;
        return this.includes(project, file);
      }),
    };
  }

  /**
   * Closes every project and waits for all cleanup attempts before reporting failures.
   *
   * @returns A promise that resolves after project cleanup.
   * @throws An AggregateError containing all project cleanup failures.
   */
  async close(): Promise<void> {
    const results = await Promise.allSettled(
      this.projects.map((project) => project.analysis.close()),
    );
    const errors = results.flatMap((result) =>
      result.status === "rejected" ? [result.reason] : [],
    );
    if (errors.length) {
      throw new AggregateError(errors, "Failed to close Stillwind analysis hosts");
    }
  }
}

/**
 * Describes the disk state of a file.
 *
 * @param file - Absolute file path.
 * @param limit - Time in milliseconds since the epoch. Omission accepts every modification time.
 * @returns The size and modification time, `missing` for an absent file, or `unknown` for a file
 * that was modified at or after `limit`.
 */
function fileStamp(file: string, limit = Infinity): string {
  const info = statSync(file, {
    throwIfNoEntry: false,
  });
  if (!info) {
    return "missing";
  }
  return info.mtimeMs >= limit ? "unknown" : `${info.size}:${info.mtimeMs}`;
}

/**
 * Chooses the cache file of each project of a configuration and the key that the configuration
 * files give, and removes the cache files that no project of this configuration uses any longer:
 * files of project indices at or above `count`, and temporary files that an interrupted write
 * left. A run that writes the same cache file at the same time can lose its write, which only makes
 * its results miss in a later run.
 *
 * @param configFile - Absolute configuration path.
 * @param dependencies - Configuration files and imports recorded during evaluation.
 * @param count - Number of projects.
 * @returns Cache options in project order. A dependency that cannot be read changes the key.
 */
async function cacheOptions(
  configFile: string,
  dependencies: readonly string[],
  count: number,
): Promise<AnalysisCacheOptions[]> {
  const contents = await Promise.all(
    [...new Set([configFile, ...dependencies])]
      .sort()
      .map(async (file) => [file, await readFile(file, "utf8").catch(() => null)] as const),
  );
  const directory = path.join(path.dirname(configFile), "node_modules", ".cache", "stillwind");
  const prefix = `analysis-${fingerprint(configFile).slice(0, 16)}-`;
  const stale = (name: string) => {
    if (!name.startsWith(prefix)) {
      return false;
    }
    const [index, ...rest] = name.slice(prefix.length).split(".");
    return rest.join(".") !== "json" || !/^\d+$/.test(index) || Number(index) >= count;
  };
  for (const name of await readdir(directory).catch(() => [])) {
    if (stale(name)) {
      await rm(path.join(directory, name), { force: true }).catch(() => {});
    }
  }
  return Array.from({ length: count }, (_, project) => ({
    file: path.join(directory, `${prefix}${project}.json`),
    key: fingerprint(JSON.stringify([contents, project])),
  }));
}
