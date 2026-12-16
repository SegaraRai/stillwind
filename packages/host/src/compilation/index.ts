/**
 * Compiles and analyzes the semantic dependencies demanded by one entry. The caller supplies
 * source operations, a native session, and a lazy semantic backend. Finalization and source-map
 * helpers adapt the generated JavaScript to a bundler's delivery paths and upstream transforms.
 */

export { analyzeModule, analyzeModules, compileModule, warnRejectedNames } from "./compiler.ts";
export { compilerModuleId, fileModuleDescriptor } from "./filesystem.ts";
export { finalizeModuleWithMap, type FinalizedModuleEdit } from "./finalize.ts";
export type { CompilerHost } from "./host.ts";
export { CompilationFailure, formatReport } from "./module-graph.ts";
export { cleanModuleId, fileSourceKind, type ModuleDescriptor } from "./module-source.ts";
export { CompilationProject, ResolutionMismatchError } from "./project.ts";
export type { PreparedSource } from "./protocol.ts";
export type { ModuleAnalysis, ModuleCompileOptions, SemanticDependency } from "./request.ts";
export {
  composeCarrierSourceMap,
  composeFrameworkSourceMap,
  composeModuleSourceMap,
  moduleSourceMap,
  type CompilerMapping,
  type UpstreamSourceMap,
} from "./source-map.ts";
export { startPhase, tracePhase, type PhaseMessage } from "./trace.ts";
