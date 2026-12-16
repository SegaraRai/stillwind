/**
 * Owns Node analysis lifetimes and captured document revisions. AnalysisWorkspace opens configured
 * filesystem projects; AnalysisProject also accepts caller-supplied hosts and semantic backends.
 * EditorProject retains the last successful compilation for preview consumers. nodePluginHost
 * loads plugin packages and plugin files for `@plugin` statements.
 */

export type { AnalysisHost } from "./analysis/host.ts";
export {
  AnalysisProject,
  type AnalysisCacheOptions,
  type AnalysisResult,
} from "./analysis/project.ts";
export { EditorProject, type EditorAnalysis, type EditorDocument } from "./editor.ts";
export { createFileSystemAnalysisHost } from "./filesystem.ts";
export { compilerOptions, cssEntrypoint } from "./options.ts";
export { nodePluginHost } from "./plugins.ts";
export { createStylesheetResolver } from "./stylesheets.ts";
export { AnalysisWorkspace, type WorkspaceProject, type WorkspaceResult } from "./workspace.ts";
