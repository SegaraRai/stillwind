import { createHash } from "node:crypto";

import type { NativeStylesheetPart } from "@stillwind/native";
import { cssBanners } from "stillwind/css";

/**
 * Packs adjacent occurrences with identical ordered producer lists without moving any rule.
 *
 * @param parts - Native partitions in stylesheet order. Input records and source-map arrays are unchanged.
 * @returns New partitions with concatenated CSS, shifted UTF-8 source-map offsets, and content hashes for merged parts.
 */
export function partitionStylesheet(
  parts: readonly NativeStylesheetPart[],
): NativeStylesheetPart[] {
  const output: NativeStylesheetPart[] = [];
  for (const part of parts) {
    const previous = output.at(-1);
    if (previous && JSON.stringify(previous.producers) === JSON.stringify(part.producers)) {
      append(previous, part);
    } else {
      output.push(copyPart(part));
    }
  }
  return output;
}

/**
 * Packs the occurrences of a split stylesheet into fewer stylesheets.
 *
 * The statement that orders the part sublayers fixes the cascade of layered occurrences, so a
 * layered occurrence can follow any other occurrence that comes after that statement. The output
 * therefore lists the occurrences that are not layered first, in their order, and packs adjacent
 * ones with identical producer lists, such as shared support before and after the utilities. The
 * layered occurrences follow, and those with an equal load signature share one occurrence at the
 * position of the first of them. The statement is shared support outside the sublayers, so it
 * stays before every layered occurrence.
 *
 * @param parts - Partitions in stylesheet order, as `partitionStylesheet` returns them. Input
 * records and source-map arrays are unchanged.
 * @param signature - Receives the index of a partition in `parts` and returns a string that is
 * equal for partitions that load together, or `undefined` when the partition must stay alone. A
 * load that selects one member of a group loads the rules of the whole group.
 * @returns The packed partitions, and for each input index the index of its output partition.
 */
export function packStylesheet(
  parts: readonly NativeStylesheetPart[],
  signature: (index: number) => string | undefined,
): { parts: NativeStylesheetPart[]; positions: number[] } {
  const output: NativeStylesheetPart[] = [];
  const positions: number[] = [];
  for (const [index, part] of parts.entries()) {
    if (part.layered) {
      continue;
    }
    const previous = output.at(-1);
    if (previous && JSON.stringify(previous.producers) === JSON.stringify(part.producers)) {
      append(previous, part);
    } else {
      output.push(copyPart(part));
    }
    positions[index] = output.length - 1;
  }
  const groups = new Map<string, number>();
  for (const [index, part] of parts.entries()) {
    if (!part.layered) {
      continue;
    }
    const group = signature(index);
    const position = group === undefined ? undefined : groups.get(group);
    if (position === undefined) {
      if (group !== undefined) {
        groups.set(group, output.length);
      }
      positions[index] = output.length;
      output.push(copyPart(part));
    } else {
      positions[index] = position;
      append(output[position]!, part);
    }
  }
  return { parts: output, positions };
}

/**
 * Copies a partition so that appending to it leaves the input record unchanged.
 *
 * @param part - Partition to copy.
 * @returns A partition with its own source-map arrays.
 */
function copyPart(part: NativeStylesheetPart): NativeStylesheetPart {
  return {
    ...part,
    sourceMap: {
      sources: [...part.sourceMap.sources],
      entries: [...part.sourceMap.entries],
    },
  };
}

/**
 * Appends the CSS of `part` to `target` and updates the derived fields of `target`.
 *
 * @param target - Copied partition that receives the CSS, source locations, and notices.
 * @param part - Partition whose CSS follows the CSS of `target`.
 */
function append(target: NativeStylesheetPart, part: NativeStylesheetPart) {
  const byteOffset = Buffer.byteLength(target.css);
  const sourceOffset = target.sourceMap.sources.length;
  target.sourceMap.sources.push(...part.sourceMap.sources);
  target.sourceMap.entries.push(
    ...part.sourceMap.entries.map((entry) => ({
      ...entry,
      source: entry.source + sourceOffset,
      generatedStart: entry.generatedStart + byteOffset,
      generatedEnd: entry.generatedEnd + byteOffset,
    })),
  );
  target.css += part.css;
  target.banners = cssBanners([...target.banners, ...part.banners]);
  target.producers = [...new Set([...target.producers, ...part.producers])].sort();
  target.layered &&= part.layered;
  target.key = createHash("sha256")
    .update(target.css)
    .update(JSON.stringify(target.banners))
    .digest("hex");
}
