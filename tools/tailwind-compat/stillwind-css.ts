import { resolveFixtureCss } from "@stillwind-internal/tools-fixture-css/stillwind-css";

/** Runs upstream utility fixtures against Stillwind's explicitly selected registry. */
export function stillwindFixtureCss(css: string): string {
  const entries: Record<string, string> = {
    tailwindcss: "stillwind",
    "tailwindcss/theme": "stillwind/theme.css",
    "tailwindcss/preflight": "stillwind/preflight.css",
    "tailwindcss/utilities": "stillwind/utilities.css",
  };
  const selected = css.replace(
    /(@import\s+)(["'])(tailwindcss(?:\/(?:theme|preflight|utilities))?)\2/g,
    (_, keyword: string, quote: string, name: string) =>
      `${keyword}${quote}${entries[name]}${quote}`,
  );
  if (/@import\s+["']stillwind(?:\/builtins\.css)?["']/.test(selected)) {
    return resolveFixtureCss(selected);
  }
  // A stylesheet imports the package before its own definitions, and
  // `utilityOrder: "authored"` depends on that position.
  const builtins = '@import "stillwind/builtins.css";\n';
  const imports = [...selected.matchAll(/@import\s[^;]*;[^\n]*\n?/g)].at(-1);
  const end = imports ? imports.index + imports[0].length : 0;
  return resolveFixtureCss(`${selected.slice(0, end)}\n${builtins}${selected.slice(end)}`);
}
