import { readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { setImmediate } from "node:timers/promises";

import { compileTailwindCss } from "@stillwind-internal/tools-tailwind/compiler";
import { parseMarkdownFixtureCases } from "@stillwind-internal/tools-tailwind/markdown-fixtures";
import { hasEquivalentDeclarationOrder } from "@stillwind-internal/tools-tailwind/property-order";

import {
  comparisonCss,
  compileParity,
  parityFixture,
  fixtureThemeKeyframes,
  type UtilityOrder,
} from "./comparison.ts";
import { intendedDifferences } from "./intended-differences.ts";
import { generatesInvalidCss } from "./invalid-upstream.ts";
import { stillwindFixtureCss } from "./stillwind-css.ts";

const root = resolve(import.meta.dirname, "../..");
const fixtureRoot = join(root, "fixtures", "tailwind-v4");
const caseRoot = join(fixtureRoot, "cases");
const limit = Number(process.env.STILLWIND_PARITY_LIMIT ?? "0");
const offset = Number(process.env.STILLWIND_PARITY_OFFSET ?? "0");
const fileFilter = process.env.STILLWIND_PARITY_FILE;
const candidateFilter = process.env.STILLWIND_PARITY_CANDIDATE;
const debugRaw = process.env.STILLWIND_PARITY_DEBUG_RAW === "1";
const quiet = process.env.STILLWIND_PARITY_QUIET === "1" || process.argv.includes("--quiet");
const summaryOnly =
  process.env.STILLWIND_PARITY_SUMMARY_ONLY === "1" || process.argv.includes("--summary-only");
const analyze = process.env.STILLWIND_PARITY_ANALYZE === "1" || process.argv.includes("--analyze");

const categories = new Map<string, number>();
const files = new Map<string, number>();
const families = new Map<string, number>();
const missingProperties = new Map<string, number>();
const extraProperties = new Map<string, number>();
const missingRegistrations = new Map<string, number>();
const extraRegistrations = new Map<string, number>();
const declarationShapes = new Map<string, number>();
const categoryExamples = new Map<string, string[]>();
const categoryFamilies = new Map<string, Map<string, number>>();

function increment(counter: Map<string, number>, key: string): void {
  counter.set(key, (counter.get(key) ?? 0) + 1);
}

function topLevelSegments(css: string): string[] {
  const segments: string[] = [];
  let start = 0;
  let depth = 0;
  let quote = "";
  let escaped = false;
  for (let index = 0; index < css.length; index += 1) {
    const character = css[index];
    if (quote) {
      if (escaped) {
        escaped = false;
      } else if (character === "\\") {
        escaped = true;
      } else if (character === quote) {
        quote = "";
      }
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
      continue;
    }
    if (character === "{") {
      depth += 1;
    } else if (character === "}") {
      depth -= 1;
      if (depth === 0) {
        segments.push(css.slice(start, index + 1));
        start = index + 1;
      }
    } else if (character === ";" && depth === 0) {
      segments.push(css.slice(start, index + 1));
      start = index + 1;
    }
  }
  if (start < css.length) {
    segments.push(css.slice(start));
  }
  return segments.filter(Boolean);
}

function withoutMetadata(css: string, includeTheme: boolean): string {
  return topLevelSegments(css)
    .filter(
      (segment) =>
        !segment.startsWith("@property ") &&
        !segment.startsWith("@layer properties") &&
        (!includeTheme || !segment.startsWith("@layer theme")),
    )
    .join("");
}

function declarationProperties(css: string): Set<string> {
  return new Set([...css.matchAll(/(?:^|[;{])((?:--)?[a-zA-Z][\w-]*):/g)].map((match) => match[1]));
}

function registeredProperties(css: string): Set<string> {
  return new Set([...css.matchAll(/@property\s+(--[a-zA-Z][\w-]*)/g)].map((match) => match[1]));
}

function hasVariant(candidate: string): boolean {
  let brackets = 0;
  let parentheses = 0;
  let escaped = false;
  for (const character of candidate) {
    if (escaped) {
      escaped = false;
      continue;
    }
    if (character === "\\") {
      escaped = true;
    } else if (character === "[") {
      brackets += 1;
    } else if (character === "]") {
      brackets -= 1;
    } else if (character === "(") {
      parentheses += 1;
    } else if (character === ")") {
      parentheses -= 1;
    } else if (character === ":" && brackets === 0 && parentheses === 0) {
      return true;
    }
  }
  return false;
}

function candidateFamily(candidate: string): string {
  let utilityStart = 0;
  let brackets = 0;
  let parentheses = 0;
  let escaped = false;
  for (let index = 0; index < candidate.length; index += 1) {
    const character = candidate[index];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (character === "\\") {
      escaped = true;
    } else if (character === "[") {
      brackets += 1;
    } else if (character === "]") {
      brackets -= 1;
    } else if (character === "(") {
      parentheses += 1;
    } else if (character === ")") {
      parentheses -= 1;
    } else if (character === ":" && brackets === 0 && parentheses === 0) {
      utilityStart = index + 1;
    }
  }
  const utility = candidate.slice(utilityStart);
  return utility
    .replaceAll(/\[[^\]]*\]/g, "[*]")
    .replaceAll(/\([^)]*\)/g, "(*)")
    .replaceAll(/-?\d+(?:\.\d+)?%?/g, "*")
    .replaceAll(/\/(?:[\w.-]+|\[[^\]]*\])/g, "/*");
}

function recordDifference(
  file: string,
  candidate: string,
  expected: string,
  received: string,
  forcedCategory?: string,
): void {
  if (!analyze) {
    return;
  }
  const withoutPropertiesExpected = withoutMetadata(expected, false);
  const withoutPropertiesReceived = withoutMetadata(received, false);
  const category =
    forcedCategory ??
    (expected === "" || expected === "@layer utilities;"
      ? "extra-output"
      : withoutPropertiesExpected === withoutPropertiesReceived
        ? "property-metadata-only"
        : withoutMetadata(expected, true) === withoutMetadata(received, true)
          ? "theme-metadata-only"
          : hasVariant(candidate)
            ? "variant-output"
            : "utility-output");
  increment(categories, category);
  increment(files, file);
  increment(families, candidateFamily(candidate));
  const familiesForCategory = categoryFamilies.get(category) ?? new Map<string, number>();
  increment(familiesForCategory, candidateFamily(candidate));
  categoryFamilies.set(category, familiesForCategory);
  const examples = categoryExamples.get(category) ?? [];
  if (examples.length < 5) {
    examples.push(`${file} ${candidate}`);
  }
  categoryExamples.set(category, examples);

  const expectedProperties = declarationProperties(withoutPropertiesExpected);
  const receivedProperties = declarationProperties(withoutPropertiesReceived);
  const missing = [...expectedProperties].filter((property) => !receivedProperties.has(property));
  const extra = [...receivedProperties].filter((property) => !expectedProperties.has(property));
  increment(
    declarationShapes,
    missing.length === 0
      ? extra.length === 0
        ? "same declaration names"
        : "extra declaration names"
      : extra.length === 0
        ? "missing declaration names"
        : "both missing and extra declaration names",
  );
  for (const property of expectedProperties) {
    if (!receivedProperties.has(property)) {
      increment(missingProperties, property);
    }
  }
  for (const property of receivedProperties) {
    if (!expectedProperties.has(property)) {
      increment(extraProperties, property);
    }
  }
  const expectedRegistrations = registeredProperties(expected);
  const receivedRegistrations = registeredProperties(received);
  for (const property of expectedRegistrations) {
    if (!receivedRegistrations.has(property)) {
      increment(missingRegistrations, property);
    }
  }
  for (const property of receivedRegistrations) {
    if (!expectedRegistrations.has(property)) {
      increment(extraRegistrations, property);
    }
  }
}

function printCounter(label: string, counter: Map<string, number>, limit = 20): void {
  console.log(`${label}:`);
  for (const [key, count] of [...counter]
    .sort((left, right) => right[1] - left[1])
    .slice(0, limit)) {
    console.log(`  ${count}\t${key}`);
  }
}

function selector(candidate: string): string {
  const escaped = candidate.replaceAll(/[^a-zA-Z0-9_-]/g, (value) =>
    value.codePointAt(0)! >= 0x80 ? value : `\\${value}`,
  );
  return /^\d/.test(candidate) ? `\\3${candidate[0]} ${escaped.slice(1)}` : escaped;
}

/** The result of comparing one candidate, or the authored CSS of a case without one. */
interface Comparison {
  /** Comparison text of the Stillwind output. Empty when Stillwind threw an error. */
  received: string;
  /** Describes a difference from Tailwind. Absent when the results are equivalent. */
  failure?: string;
  /** Whether Tailwind generates invalid CSS, so there is no output to compare. */
  excluded?: boolean;
}

let printed = 0;

/** Prints the difference of one candidate, up to 20 differences in each run. */
function printDifference(label: string, expected: string, detail: string): void {
  if (!quiet && printed < 20) {
    printed += 1;
    console.error(`\n--- ${label} ---\nTailwind: ${expected}\n${detail}`);
  }
}

/** Names one comparison, with the ordering mode when it is not the default. */
function comparisonLabel(name: string, candidate: string, utilityOrder: UtilityOrder): string {
  const label = `${name} ${candidate}`.trimEnd();
  return utilityOrder === "authored" ? label : `${label} (utilityOrder: ${utilityOrder})`;
}

/** Compiles one candidate of a fixture with both compilers and compares the CSS. */
async function compare(
  file: string,
  name: string,
  input: string,
  frames: ReadonlySet<string>,
  candidate: string,
  utility: string,
  utilityOrder: UtilityOrder,
): Promise<Comparison> {
  const label = comparisonLabel(name, candidate, utilityOrder);
  const source = `import { style } from "stillwind/react"; const props = style(${JSON.stringify(utility)});`;
  const tailwind = await compileTailwindCss({
    css: input,
    candidates: [utility],
    base: fixtureRoot,
    from: join(fixtureRoot, "parity-theme.css"),
  });
  const expected = comparisonCss(tailwind, frames);
  let native: {
    css: string;
    classes: {
      className: string;
    }[];
    diagnostics: unknown[];
  };
  let received = "";
  try {
    native = compileParity(source, stillwindFixtureCss(input), utilityOrder) as typeof native;
    received = comparisonCss(
      native.classes.length === 0
        ? native.css
        : native.css.replaceAll(native.classes[0].className, selector(utility)),
    );
  } catch (error) {
    recordDifference(file, candidate, expected, "", "native-exception");
    printDifference(label, expected, String(error));
    return { received: "", failure: `${label}: native exception ${String(error)}` };
  }
  const rejected = native.diagnostics.length !== 0 || native.classes.length === 0;
  if (generatesInvalidCss(candidate)) {
    return rejected
      ? { received, excluded: true }
      : { received, failure: `${label}: accepted CSS that Tailwind generates as invalid` };
  }
  // Lowering nested rules can produce rules that only a second pass merges.
  const equivalent =
    expected === received ||
    hasEquivalentDeclarationOrder(expected, received) ||
    comparisonCss(expected) === comparisonCss(received);
  if (rejected) {
    // A rejected/empty candidate must not hide extra generated CSS. A fixture
    // with no style call still compares its authored @apply output directly.
    if (equivalent && (expected === "" || native.diagnostics.length === 0)) {
      return { received };
    }
    recordDifference(file, candidate, expected, "", "unresolved");
    printDifference(
      `${label} (unresolved)`,
      expected,
      `Stillwind: ${received}${debugRaw ? `\nNative diagnostics: ${JSON.stringify(native.diagnostics)}\nRaw: ${native.css}` : ""}`,
    );
    return { received, failure: `${label}: unresolved by Stillwind` };
  }
  if (equivalent || (expected === "@layer utilities;" && received === "")) {
    return { received };
  }
  recordDifference(file, candidate, expected, received);
  printDifference(
    label,
    expected,
    `Stillwind: ${received}${debugRaw ? `\nRaw: ${native.css}` : ""}`,
  );
  return { received, failure: label };
}

const failures: string[] = [];
const unusedDifferences = new Set(intendedDifferences);
let checked = 0;
let compared = 0;
let skipped = 0;
for (const file of readdirSync(caseRoot)
  .filter((name) => name.endsWith(".fixture.md"))
  .filter((name) => !fileFilter || name === fileFilter)
  .sort()) {
  const markdown = readFileSync(join(caseRoot, file), "utf8");
  for (const fixtureCase of parseMarkdownFixtureCases(markdown)) {
    if (/@(?:source|config|plugin|reference)\b/.test(fixtureCase.input)) {
      skipped += fixtureCase.candidates.split(/\s+/).filter(Boolean).length;
      continue;
    }
    const adapted = parityFixture(fixtureCase.input);
    const input = adapted.css;
    const frames = fixtureThemeKeyframes(input);
    // The order of the package's utilities matches Tailwind in both modes, so only the
    // cases that define utilities depend on the mode.
    const utilityOrders: UtilityOrder[] = /@utility\b/.test(input)
      ? ["authored", "tailwind"]
      : ["authored"];
    const candidates = fixtureCase.candidates.split(/\s+/).filter(Boolean);
    if (candidates.length === 0) {
      candidates.push("");
    }
    for (const candidate of candidates.filter(
      (value) => !candidateFilter || value === candidateFilter,
    )) {
      if (checked < offset) {
        checked += 1;
        continue;
      }
      if (limit > 0 && checked >= limit) {
        break;
      }
      checked += 1;
      if (checked % 250 === 0) {
        await setImmediate();
      }
      for (const utilityOrder of utilityOrders) {
        const result = await compare(
          file,
          fixtureCase.name,
          input,
          frames,
          candidate,
          adapted.candidate(candidate),
          utilityOrder,
        );
        compared += 1;
        const label = comparisonLabel(fixtureCase.name, candidate, utilityOrder);
        const intended = intendedDifferences.find(
          (entry) =>
            entry.name === fixtureCase.name &&
            entry.candidate === candidate &&
            (entry.utilityOrder ?? utilityOrder) === utilityOrder,
        );
        if (intended) {
          unusedDifferences.delete(intended);
          if (!result.failure) {
            failures.push(`${label}: matches Tailwind; remove its intended difference`);
          } else if (result.received !== intended.css) {
            failures.push(
              `${label}: differs from the intended CSS\n  expected ${intended.css}\n  received ${result.received}`,
            );
          }
        } else if (result.failure) {
          failures.push(result.failure);
        } else if (result.excluded) {
          skipped += 1;
        }
      }
    }
    if (limit > 0 && checked >= limit) {
      break;
    }
  }
  if (limit > 0 && checked >= limit) {
    break;
  }
}
if (!limit && !offset && !fileFilter && !candidateFilter) {
  for (const { name, candidate } of unusedDifferences) {
    failures.push(`${name} ${candidate}: the intended difference names no fixture candidate`);
  }
}

console.log(
  `Tailwind minified parity: ${compared - failures.length}/${compared} passed (${skipped} excluded by scope or invalid upstream CSS, ${intendedDifferences.length} intended differences)`,
);
if (analyze) {
  printCounter("Difference categories", categories);
  console.log("Category examples:");
  for (const [category, examples] of categoryExamples) {
    console.log(`  ${category}: ${examples.join(", ")}`);
  }
  for (const [category, categoryCounter] of categoryFamilies) {
    printCounter(`Candidate families for ${category}`, categoryCounter, 30);
  }
  printCounter("Declaration mismatch shapes", declarationShapes);
  printCounter("Fixture files", files);
  printCounter("Candidate families", families, 40);
  printCounter("Most frequently missing declaration properties", missingProperties, 30);
  printCounter("Most frequently extra declaration properties", extraProperties, 30);
  printCounter("Most frequently missing @property registrations", missingRegistrations, 30);
  printCounter("Most frequently extra @property registrations", extraRegistrations, 30);
}
if (failures.length > 0) {
  if (!summaryOnly) {
    console.error(failures.map((failure) => `- ${failure}`).join("\n"));
  }
  process.exitCode = 1;
}
