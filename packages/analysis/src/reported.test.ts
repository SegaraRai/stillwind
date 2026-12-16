import type { ModuleAnalysis, PreparedSource, WorkspaceResult } from "@stillwind/host";
import { expect, test } from "vite-plus/test";

import { reportedResults } from "./reported.ts";

function source(moduleId: string): PreparedSource {
  return {
    moduleId,
    resolverId: `/root/${moduleId}`,
    document: {
      uri: `file:///root/${moduleId}`,
      code: "export const value = 1;",
    },
  } as PreparedSource;
}

test("reported results keep dependency status and the sources that unverified ranges name", () => {
  const graph = {
    entry: "entry.ts",
    coverage: "observed",
    modules: [{ moduleId: "entry.ts" }],
    batches: [{ module: "entry.ts", reports: [] }],
    fixes: [[]],
    sources: [source("entry.ts"), source("shared.ts"), source("missing.ts")],
    dependencies: [{ importer: "/root/entry.ts", specifier: "./missing", status: "unsupported" }],
    unverified: [{ moduleId: "missing.ts", start: 0, end: 6, reason: "no facts" }],
    generation: "blocked",
  } as unknown as ModuleAnalysis;
  const results: WorkspaceResult[] = [
    {
      project: 0,
      config: "/root/stillwind.config.ts",
      result: {
        entry: "/root/entry.ts",
        revision: 1,
        status: "incomplete",
        reports: [],
        graph,
      },
    },
  ];

  const [reported] = reportedResults(results);

  expect(reported.result.graph).toEqual({
    entry: "entry.ts",
    coverage: "observed",
    sources: [source("missing.ts")],
    dependencies: graph.dependencies,
    unverified: graph.unverified,
    generation: "blocked",
  });
  expect(results[0].result.graph).toBe(graph);
});
