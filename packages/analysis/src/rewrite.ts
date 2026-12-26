import type { AnalysisWorkspace, EditorEdit } from "@stillwind/host";
import { fingerprint } from "@stillwind/native";

import type { ReportedResult } from "./reported.ts";

/**
 * Rewrite mode: utility sorting, converged lint fixes, or converged lint fixes followed by sorting.
 */
export type RewriteOperation = "sort" | "fixes" | "fixes-and-sort";

/**
 * Failed rewrite planning with the analysis results that prevented writing.
 */
export class RewriteFailure extends Error {
  readonly results: ReportedResult[];

  constructor(message: string, results: ReportedResult[]) {
    super(message);
    this.results = results;
    this.name = "RewriteFailure";
  }
}

/**
 * Original buffer and ranges excluded by a formatter adapter. Paths are absolute.
 */
export interface RewriteInput {
  /** Absolute target path used for workspace membership and dependency resolution. */
  file: string;
  /** Complete original text against which edits are measured. */
  source: string;
  /** Half-open UTF-16 ranges in source. Only sorting accepts protected ranges. */
  protectedRanges?:
    | readonly {
        /** Inclusive original UTF-16 offset. */
        start: number;
        /** Exclusive original UTF-16 offset. */
        end: number;
      }[]
    | undefined;
}

/**
 * Replacement text and independent project findings for one original buffer.
 */
export interface RewriteResult {
  /** Absolute path copied from the corresponding input. */
  file: string;
  /** Final text after sorting or converged fixes. */
  code: string;
  /** Sorting edits in the input buffer. Iterated lint fixes omit these edits. */
  edits: EditorEdit[];
  /** Findings for the analyzed input of the final pass, in project order. */
  results: ReportedResult[];
}

/**
 * A target that could not be read, rewritten, or saved.
 */
export interface RewriteFileFailure {
  /** Absolute path of the failed target. */
  file: string;
  /** Reason that reading, planning, or saving this target failed. */
  message: string;
  /** Analysis findings captured before planning failed, when available. */
  results: ReportedResult[];
}

/**
 * Independent target outcomes from a shared set of captured buffers.
 */
export interface RewriteBatchResult {
  /** Successful replacements in input order. */
  outputs: RewriteResult[];
  /** Failed targets in input order. */
  failures: RewriteFileFailure[];
}

/** Workspace operations that rewriting needs. Preparation is optional. */
type RewriteWorkspace = Pick<
  AnalysisWorkspace,
  "invalidate" | "update" | "analyze" | "query" | "closeDocument"
> &
  Partial<Pick<AnalysisWorkspace, "prepare">>;

/**
 * Owns buffer versions while computing changes against one workspace. Calls must be serialized.
 */
export class SourceRewriter {
  /** Increasing version assigned to every buffer in each rewrite pass. */
  #version = 0;
  /** Open workspace whose buffers are reserved for this rewriter. */
  readonly #workspace: RewriteWorkspace;

  /**
   * Attaches rewriting to a workspace whose buffers the caller reserves for this rewriter.
   *
   * @param workspace - Open workspace. Serialize rewrite calls and avoid concurrent updates to input paths.
   * When prepare is available, the rewriter calls it after installing each pass's buffers.
   */
  constructor(workspace: RewriteWorkspace) {
    this.#workspace = workspace;
  }

  /**
   * Computes sorting or converged lint fixes without saving files. All input buffers are visible
   * to dependency analysis. After distinct paths are validated, captured
   * buffers are removed even when rewriting fails. Preparation runs once before each pass's per-file queries.
   *
   * @param inputs - Distinct absolute paths and complete text. Only sorting uses protected ranges.
   * @param operation - One sort pass, lint-fix passes until the text stops changing, or converged
   * lint fixes followed by a sort pass and final analysis when sorting changes any buffer.
   * @param current - Whether the workspace already reflects the files on disk. Omission discards
   * its retained analysis first, so that the rewrite reads the current files.
   * @returns Successful buffers and failures in input order. Failed buffers retain their original
   * text in subsequent passes. Fixes return no edits because their offsets span several passes.
   * @throws If paths repeat or workspace invalidation, preparation, buffer installation, or cleanup fails.
   */
  async rewrite(
    inputs: readonly RewriteInput[],
    operation: RewriteOperation,
    current = false,
  ): Promise<RewriteBatchResult> {
    if (new Set(inputs.map((input) => input.file)).size !== inputs.length) {
      throw new Error("Rewrite inputs must have distinct file paths");
    }
    const loopOperation = operation === "sort" ? "sort" : "fixes";
    let buffers = inputs;
    const failures = new Map<string, RewriteFileFailure>();
    const originals = new Map(inputs.map((input) => [input.file, input.source]));
    const seen = new Map(inputs.map((input) => [input.file, new Set<string>()]));
    try {
      if (!current) {
        this.#workspace.invalidate();
      }
      for (;;) {
        const snapshot = JSON.stringify([
          buffers.map((input) => input.source),
          [...failures.keys()],
        ]);
        const version = ++this.#version;
        for (const input of buffers) {
          this.#workspace.update(input.file, input.source, version);
        }
        await this.#workspace.prepare?.(
          buffers.filter((input) => !failures.has(input.file)).map((input) => input.file),
        );
        const outputs: RewriteResult[] = [];
        let changed = false;
        for (const input of buffers) {
          if (failures.has(input.file)) {
            continue;
          }
          try {
            const output = await this.#rewriteBuffer(input, loopOperation);
            if (loopOperation === "fixes" && output.code !== input.source) {
              const history = seen.get(input.file)!;
              if (history.has(snapshot)) {
                throw new RewriteFailure("Stillwind fixes did not converge", output.results);
              }
              if (history.size >= 10) {
                throw new RewriteFailure("Stillwind fixes exceeded ten passes", output.results);
              }
              history.add(snapshot);
              changed = true;
            }
            outputs.push(output);
          } catch (error) {
            failures.set(input.file, {
              file: input.file,
              message: error instanceof Error ? error.message : String(error),
              results: error instanceof RewriteFailure ? error.results : [],
            });
            changed ||= input.source !== originals.get(input.file);
          }
        }
        if (loopOperation === "sort" || !changed) {
          if (operation === "fixes-and-sort") {
            return await this.#sortAndAnalyze(inputs, buffers, failures);
          }
          return {
            outputs: outputs.map((output) => ({
              ...output,
              edits: operation === "sort" ? output.edits : [],
            })),
            failures: inputs.flatMap((input) => {
              const failure = failures.get(input.file);
              return failure ? [failure] : [];
            }),
          };
        }
        const replacements = new Map(outputs.map((output) => [output.file, output.code]));
        buffers = inputs.map((input) => ({
          file: input.file,
          source: replacements.get(input.file) ?? input.source,
        }));
      }
    } finally {
      for (const input of inputs) {
        this.#workspace.closeDocument(input.file);
      }
    }
  }

  /**
   * Runs one sort pass on buffers that survived lint fixes and re-analyzes surviving targets when
   * sorting changes any buffer, so returned diagnostics match the final text and positions.
   *
   * @param inputs - Original rewrite inputs, used to preserve result order and restore failed
   * targets when installing sorted buffers.
   * @param buffers - Converged post-fix buffers already installed and prepared in the workspace.
   * @param failures - Accumulated per-file failures keyed by path. Targets whose sort pass fails
   * are added to this map.
   * @returns Successful outputs and failures in input order. Outputs carry empty `edits` because
   * replacements span multiple passes.
   * @throws If installing, preparing, or re-analyzing the sorted buffers fails.
   */
  async #sortAndAnalyze(
    inputs: readonly RewriteInput[],
    buffers: readonly RewriteInput[],
    failures: Map<string, RewriteFileFailure>,
  ): Promise<RewriteBatchResult> {
    const outputs: RewriteResult[] = [];
    let sortedChanged = false;
    for (const input of buffers) {
      if (failures.has(input.file)) {
        continue;
      }
      try {
        const output = await this.#rewriteBuffer(input, "sort");
        if (output.code !== input.source) {
          sortedChanged = true;
        }
        outputs.push({
          ...output,
          edits: [],
        });
      } catch (error) {
        failures.set(input.file, {
          file: input.file,
          message: error instanceof Error ? error.message : String(error),
          results: error instanceof RewriteFailure ? error.results : [],
        });
      }
    }
    if (sortedChanged && outputs.length) {
      const replacements = new Map(outputs.map((output) => [output.file, output.code]));
      const version = ++this.#version;
      for (const input of inputs) {
        this.#workspace.update(input.file, replacements.get(input.file) ?? input.source, version);
      }
      await this.#workspace.prepare?.(outputs.map((output) => output.file));
      for (const output of outputs) {
        output.results = await this.#workspace.analyze(output.file);
      }
    }
    return {
      outputs,
      failures: inputs.flatMap((input) => {
        const failure = failures.get(input.file);
        return failure ? [failure] : [];
      }),
    };
  }

  /**
   * Re-analyzes surviving rewrite outputs after external hooks modify their text, so Stillwind
   * diagnostics match the final buffer contents and positions.
   *
   * @param inputs - Original rewrite inputs, used to restore unmodified or failed targets.
   * @param outputs - Surviving outputs whose `code` has been updated by hooks. Their `results`
   * arrays are replaced in place.
   * @throws If installing, preparing, analyzing, or closing buffers fails.
   */
  async reanalyze(
    inputs: readonly RewriteInput[],
    outputs: readonly RewriteResult[],
  ): Promise<void> {
    if (!outputs.length) {
      return;
    }
    const replacements = new Map(outputs.map((output) => [output.file, output.code]));
    const version = ++this.#version;
    try {
      for (const input of inputs) {
        this.#workspace.update(input.file, replacements.get(input.file) ?? input.source, version);
      }
      await this.#workspace.prepare?.(outputs.map((output) => output.file));
      for (const output of outputs) {
        output.results = await this.#workspace.analyze(output.file);
      }
    } finally {
      for (const input of inputs) {
        this.#workspace.closeDocument(input.file);
      }
    }
  }

  /**
   * Analyzes one installed buffer and requires matching project answers to produce the same text.
   *
   * @param input - Buffer already installed in the workspace for the current pass.
   * @param operation - Sort or fixes query to apply to the original text of this pass.
   * @returns The first project's edits and all project findings, or unchanged text outside every scope.
   * @throws If analysis is incomplete, syntax is invalid, answers are missing or stale, or projects disagree.
   */
  async #rewriteBuffer(input: RewriteInput, operation: "sort" | "fixes"): Promise<RewriteResult> {
    const results = await this.#workspace.analyze(input.file);
    if (results.some(({ result }) => result.status !== "complete")) {
      const reasons = results.flatMap(({ result }) =>
        result.status === "complete"
          ? []
          : [result.error ?? result.graph?.unverified[0]?.reason ?? result.status],
      );
      throw new RewriteFailure(
        `Incomplete analysis for ${input.file}: ${reasons.join("; ")}`,
        results,
      );
    }
    const syntaxErrors = results.flatMap(({ result }) =>
      result.reports.filter((report) => ["SW10001", "SW10002"].includes(report.code)),
    );
    if (syntaxErrors.length) {
      throw new RewriteFailure(
        `Cannot rewrite ${input.file}: ${syntaxErrors.map((report) => report.message).join("; ")}`,
        results,
      );
    }
    const answers = await this.#workspace.query(
      input.file,
      operation === "sort"
        ? {
            kind: "sort",
            protectedRanges: input.protectedRanges,
          }
        : {
            kind: "fixes",
          },
    );
    if (answers.length !== results.length) {
      throw new Error(`Missing rewrite result for ${input.file}`);
    }
    const revision = fingerprint(input.source);
    const candidates = answers.map(({ result }) => {
      if (result.revision !== revision) {
        throw new Error(`Stale edits for ${input.file}`);
      }
      const edits = result.edits ?? [];
      return {
        code: applySourceEdits(input.source, edits),
        edits,
      };
    });
    const first = candidates[0] ?? {
      code: input.source,
      edits: [],
    };
    if (candidates.some((candidate) => candidate.code !== first.code)) {
      throw new Error(`Conflicting project rewrites for ${input.file}`);
    }
    return {
      file: input.file,
      ...first,
      results,
    };
  }
}

/**
 * Applies edits from the end of the original text after validating their ranges.
 *
 * @param source - Original text from which all edit offsets were measured.
 * @param edits - Half-open ranges with safe integer UTF-16 offsets, in any order. The array is unchanged.
 * @returns Text with every replacement applied.
 * @throws If a range is invalid, outside the source, or overlaps another range.
 */
export function applySourceEdits(source: string, edits: readonly EditorEdit[]): string {
  const ordered = [...edits].sort((a, b) => a.start - b.start || a.end - b.end);
  let end = 0;
  for (const edit of ordered) {
    if (
      !Number.isSafeInteger(edit.start) ||
      !Number.isSafeInteger(edit.end) ||
      edit.start < end ||
      edit.end < edit.start ||
      edit.end > source.length
    ) {
      throw new Error("Invalid or overlapping source edits");
    }
    end = edit.end;
  }
  for (const edit of ordered.reverse()) {
    source = source.slice(0, edit.start) + edit.newText + source.slice(edit.end);
  }
  return source;
}
