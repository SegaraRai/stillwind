import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { parseArgs } from "node:util";

import { __unstable__loadDesignSystem as load } from "tailwindcss";
import { format } from "vite-plus/fmt";

const require = createRequire(import.meta.url);
const root = resolve(import.meta.dirname, "../..");
const version = JSON.parse(
  readFileSync(require.resolve("tailwindcss/package.json"), "utf8"),
).version;
const {
  values: { check },
} = parseArgs({
  options: {
    check: {
      type: "boolean",
      default: false,
    },
  },
});
const css = `
@utility order-many { color:red; color:blue; --extra:; }
@utility order-one { color:red; }
@utility order-second { color:red; background-color:blue; }
@utility order-unknown { unknown:1; }
@utility order-empty { --empty:; }
@utility order-sort { --tw-sort:margin; color:red; display:block; }
@utility order-invalid-sort { --tw-sort:invalid; color:red; }
@utility order-sort-important { --tw-sort:margin!important; color:red; }
@utility order-nested { color:red; @media (width > 1px) { display:block; --extra:; } }
@utility order-apply { @apply flex mb-4; opacity:.8; }
@utility order-apply-only { @apply mb-4; }
@utility order-apply-last { opacity:.8; @apply mb-4; }
@utility order-apply-chain { @apply order-apply p-2; }
@utility order-apply-variant { @apply hover:mb-4 flex; }
@utility order-apply-important { @apply mb-4! flex; }
@utility order-apply-nested { color:red; &:hover { @apply mb-4 flex; } }
@utility order-apply-sort { @apply flex size-4; opacity:.8; }
@utility order-apply-sort-chain { @apply order-apply-sort mb-4; }
@utility order-apply-sort-variant { @apply hover:size-4 opacity-50; }
@utility order-apply-custom-sort { @apply order-sort p-2; }
@utility order-apply-shadow { @apply shadow-md text-sm border-t; }
@utility rank-2 { color:red; }
@utility rank-02 { color:red; }
@utility rank-10 { color:red; }
`;
const system = await load(readFileSync(require.resolve("tailwindcss/theme.css"), "utf8") + css);
const candidates = [
  ...system.getClassList().map(([name]) => name),
  "[unknown:1]",
  "[color:red]",
  "[--x:1]",
  "[margin:1px]",
  "rank-2!",
  "rank-10!",
  "w-2.5",
  "w-10",
];
const signatures = new Set<string>();
const keys = [];
for (const candidate of candidates) {
  const asts = system.parseCandidate(candidate).flatMap((value) => system.compileAstNodes(value));
  if (asts.length !== 1) {
    continue;
  }
  const { propertySort } = asts[0];
  const signature = JSON.stringify([
    candidate.replace(
      /(?:\d.*|red.*|blue.*|slate.*|gray.*|zinc.*|neutral.*|stone.*|amber.*|yellow.*|lime.*|green.*|emerald.*|teal.*|cyan.*|sky.*|indigo.*|violet.*|purple.*|fuchsia.*|pink.*|rose.*)$/,
      "*",
    ),
    propertySort,
  ]);
  if (signatures.has(signature) && !/^(?:order|rank)-/.test(candidate)) {
    continue;
  }
  signatures.add(signature);
  keys.push({ candidate, ...propertySort });
}
const ordered = system
  .getClassOrder(keys.map((key) => key.candidate))
  .sort((a, b) => (a[1]! < b[1]! ? -1 : a[1]! > b[1]! ? 1 : 0))
  .map(([candidate]) => candidate);
const output =
  JSON.stringify(
    {
      version,
      css,
      stillwindCss: css.replace(
        /@utility (\S+) \{ --tw-sort:([^;!]+)(?:!important)?;/g,
        "@utility $1 (tw-sort: $2) {",
      ),
      keys,
      ordered,
    },
    null,
    2,
  ) + "\n";
const path = resolve(root, "fixtures/tailwind-v4/utility-order.json");
const formatted = await format(path, output);
if (formatted.errors.length > 0) {
  throw new Error(`Cannot format utility-order fixture: ${JSON.stringify(formatted.errors)}`);
}
if (check) {
  if (
    JSON.stringify(JSON.parse(readFileSync(path, "utf8"))) !== JSON.stringify(JSON.parse(output))
  ) {
    throw new Error("Utility-order fixture is stale");
  }
} else {
  writeFileSync(path, formatted.code);
}
console.log(
  `${check ? "Verified" : "Generated"} ${keys.length} Tailwind ${version} utility ordering keys`,
);
