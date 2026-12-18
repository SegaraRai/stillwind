/**
 * Supplies declaration identities and module resolution for prepared sources. TypeFactsBackend
 * defines the contract for custom checkers; TypeScriptFactsService implements it for Node using
 * a reusable checker selected by resolveTypeFactsEnvironment.
 */

export {
  TypeFactsError,
  type AvailableFacts,
  type CheckerSpan,
  type SemanticInputs,
  type TypeFactsBackend,
  type TypeFactSource,
  type UnverifiedRange,
} from "./backend.ts";
export { resolveTypeFactsEnvironment } from "./node/environment.ts";
export { TypeScriptFactsService } from "./node/service.ts";
export type { TypeScriptFactsStats } from "./tsrs/checker.ts";
export type { TypeFactsEnvironment, TypeFactsInputs, TypeScriptProject } from "./tsrs/project.ts";
export type { TypeFact } from "./tsrs/service.ts";
