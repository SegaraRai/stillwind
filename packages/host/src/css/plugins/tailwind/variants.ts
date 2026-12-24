/**
 * Converts the variants of a Tailwind configuration theme into Stillwind variant definitions.
 *
 * The rules follow Tailwind CSS 4.3.5 (compat/screens-config.ts and compat/theme-variants.ts).
 */

import type { NativeThemeToken } from "@stillwind/native";

import { identifier } from "./css.ts";

/** Config keys whose entries name values of the built-in variant with the same name. */
const NAMED_VALUES = ["aria", "data", "supports"];

/**
 * Defines the variants of the `screens`, `aria`, `data`, and `supports` theme sections.
 *
 * An entry such as `aria: { polite: 'live="polite"' }` makes `aria-polite` mean
 * `aria-[live="polite"]`. A screen that is not a string becomes a media query, and a new name
 * follows the breakpoints. An ordinary `--breakpoint-*` definition with its name wins.
 *
 * @param section - Returns one resolved section of the user's configuration.
 * @param breakpoints - Active `--breakpoint-*` tokens by name without the namespace.
 * @param replaced - Whether the configuration replaces `screens` instead of extending it. As in
 * Tailwind, the variants of the default breakpoints then remain, although the variables do not.
 * @returns Variant names with their CSS definitions.
 */
export function configuredVariants(
  section: (key: string) => unknown,
  breakpoints: ReadonlyMap<string, NativeThemeToken>,
  replaced: boolean,
): Map<string, string> {
  const variants = new Map<string, string>();
  for (const root of NAMED_VALUES) {
    for (const [key, value] of entries(section(root))) {
      if (typeof value === "string") {
        const name = `${root}-${key}`;
        variants.set(
          name,
          `@custom-variant ${identifier(name)}{@variant ${root}-[${arbitrary(value)}]{@slot;}}`,
        );
      }
    }
  }
  /**
   * Defines a screen. The `@custom-variant` replaces a built-in variant of the same name, such
   * as `portrait`, which keeps its position as in Tailwind. The `@stillwind-variant` only gives
   * other names a position: that of the breakpoint with the name, or after the breakpoints.
   * @param name - Screen name.
   * @param query - Media query list.
   */
  const screen = (name: string, query: string) => {
    const sort = breakpoints.has(name) ? ", sort: --breakpoint-*, direction: asc, bare: true" : "";
    const body = `{@media ${query}{@slot;}}`;
    variants.set(
      name,
      `@stillwind-variant ${identifier(name)} (group: breakpoint${sort})${body}` +
        `@custom-variant ${identifier(name)}${body}`,
    );
  };
  const screens = entries(section("screens"));
  if (replaced) {
    const names = new Set(screens.map(([name]) => name));
    for (const [name, token] of breakpoints) {
      if (token.fallback && !names.has(name)) {
        screen(name, mediaQuery(token.value));
      }
    }
  }
  for (const [name, value] of screens) {
    const token = breakpoints.get(name);
    if (typeof value === "string" || (token && !token.fallback)) {
      continue;
    }
    const query = mediaQuery(value);
    if (query) {
      screen(name, query);
    }
  }
  return variants;
}

/**
 * Lists the entries of a config section.
 *
 * @param section - Resolved section.
 * @returns Its entries, or an empty list for a value that is not an object.
 */
function entries(section: unknown): [string, unknown][] {
  return section && typeof section === "object" ? Object.entries(section) : [];
}

/**
 * Writes text as the value of an arbitrary variant.
 *
 * @param value - CSS text, such as `selector(h2 > p)`.
 * @returns The text with escaped underscores, and with underscores in place of whitespace.
 */
function arbitrary(value: string): string {
  return value.trim().replaceAll("_", "\\_").replace(/\s+/g, "_");
}

/**
 * Converts the value of a screen to a media query list, as Tailwind's `buildMediaQuery()` does.
 *
 * @param value - Minimum width, `{ min, max }`, `{ raw }`, or a list of them.
 * @returns The queries separated by commas, or an empty string without a valid entry.
 */
function mediaQuery(value: unknown): string {
  return (Array.isArray(value) ? value : [value])
    .map((entry: unknown) => {
      const { raw, min, max } = (
        typeof entry === "string" ? { min: entry } : entry && typeof entry === "object" ? entry : {}
      ) as Record<string, string | undefined>;
      if (raw !== undefined) {
        return raw;
      }
      if (min === undefined && max === undefined) {
        return "";
      }
      return `(${max === undefined ? "" : `${max} >= `}width${min === undefined ? "" : ` >= ${min}`})`;
    })
    .filter(Boolean)
    .join(", ");
}
