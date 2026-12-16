import type { AnalysisResult, ModuleAnalysis, WorkspaceResult } from "@stillwind/host";

/**
 * The part of an analysis graph that a worker returns to the process that started it. Compiled
 * module outputs, diagnostic batches, and fix lists stay in the worker, because reports and
 * rewritten text already carry their effect. `sources` contains only the sources that an
 * unverified range names, so that callers can convert the range to a line and column.
 */
export type ReportedGraph = Omit<ModuleAnalysis, "modules" | "batches" | "fixes">;

/** An analysis result in project scope with a {@link ReportedGraph} in place of the full graph. */
export interface ReportedResult extends Omit<WorkspaceResult, "result"> {
  /** Captured result whose graph, when present, is reduced to the reported fields. */
  result: Omit<AnalysisResult, "graph"> & {
    /** Reduced graph. Omitted on discard or early failure, as in the full result. */
    graph?: ReportedGraph;
  };
}

/**
 * Reduces analysis results before a worker sends them to its parent process. A full graph repeats
 * every dependency source and compiled module for each target, so the results of a large project
 * can exceed the longest string that the IPC channel can serialize.
 *
 * @param results - Full or already reduced results. The array and its entries are not changed.
 * @returns New results in the same order, with reduced graphs.
 */
export function reportedResults(results: readonly ReportedResult[]): ReportedResult[] {
  return results.map((entry) => {
    const graph = entry.result.graph;
    if (!graph) {
      return entry;
    }
    const named = new Set(graph.unverified.map((range) => range.moduleId));
    return {
      ...entry,
      result: {
        ...entry.result,
        graph: {
          entry: graph.entry,
          coverage: graph.coverage,
          sources: graph.sources.filter((source) => named.has(source.moduleId)),
          dependencies: graph.dependencies,
          unverified: graph.unverified,
          generation: graph.generation,
        },
      },
    };
  });
}
