/**
 * Shared configuration entry point for build integrations and analysis hosts.
 * Define and evaluate configuration exports with defineConfig and resolveConfig.
 * Node discovery and file evaluation are available from @stillwind/config/node.
 */

export {
  normalizeCompilerConfig,
  validateCompilerConfig,
  type BaseConfig,
  type BuildConfig,
  type BuildOptions,
  type NormalizedCompilerConfig,
  type SourceLocationOptions,
  type TailwindConfig,
  type UtilitySortOptions,
} from "./compiler.ts";
export {
  captureProjectConfig,
  defineConfig,
  resolveConfig,
  validateConfig,
  type AnalysisProjectConfig,
  type CapturedProjectConfig,
  type PreviewOptions,
  type ProjectionProvider,
  type SourceProvider,
  type SourceProviderContext,
  type StillwindConfig,
  type StillwindConfigExport,
  type StillwindConfigFactory,
} from "./configuration.ts";
export {
  defineHook,
  type AnalysisHook,
  type FormatHookFile,
  type HookCommand,
  type HookContext,
  type HookMode,
} from "./hooks.ts";
export { lintPresets } from "./lint-presets.ts";
export { lintRules, type LintCategory, type LintRule } from "./lint-rules.ts";
export {
  mergeLintConfig,
  resolveLintConfig,
  type ArbitrarySpacingOptions,
  type CanonicalUtilitiesOptions,
  type ConflictingUtilitiesOptions,
  type DefinitionScope,
  type ImportantOptions,
  type LengthUnitsOptions,
  type LintConfig,
  type LintPreset,
  type LintRules,
  type LintScope,
  type LintSeverity,
  type LogicalPropertiesOptions,
  type MarkerUseOptions,
  type ResolvedLintRules,
  type RestrictedDeclarationsOptions,
  type RestrictedThemeTokensOptions,
  type RestrictedUtilitiesOptions,
  type VariantDirectiveOptions,
} from "./lint.ts";
export { mergeConfig } from "./merge.ts";
export {
  definePlugin,
  type PluginContext,
  type PluginDirectoryEntry,
  type PluginWatchKind,
  type StillwindPlugin,
} from "./plugins.ts";
export { configurationFiles } from "./resolution.ts";
export type { InlineConfig, SerializableInlineConfig } from "./resolution.ts";
