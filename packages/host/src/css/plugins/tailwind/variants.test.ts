import { expect, test } from "vite-plus/test";

import { configuredVariants } from "./variants.ts";

const breakpoint = (value: string, fallback: boolean) => ({
  name: "",
  value,
  fallback,
  inline: false,
});

test("aria, data, and supports entries name values of the built-in variants", () => {
  const theme: Record<string, unknown> = {
    aria: { polite: 'live="polite"' },
    data: { my_state: 'my_state="on off"' },
    supports: { child: "selector(h2 > p)" },
  };
  expect(Object.fromEntries(configuredVariants((key) => theme[key], new Map(), false))).toEqual({
    "aria-polite": '@custom-variant aria-polite{@variant aria-[live="polite"]{@slot;}}',
    "data-my_state": '@custom-variant data-my_state{@variant data-[my\\_state="on_off"]{@slot;}}',
    "supports-child":
      "@custom-variant supports-child{@variant supports-[selector(h2_>_p)]{@slot;}}",
  });
});

test("screens become media queries unless a string or an ordinary breakpoint defines them", () => {
  const screens = {
    wide: "90rem",
    own: { max: "1px" },
    sm: { min: "41rem", max: "50rem" },
    tall: { raw: "(min-height: 800px)" },
    both: [{ max: "2px" }, "3rem"],
    empty: {},
  };
  const breakpoints = new Map([
    ["own", breakpoint("9rem", false)],
    ["sm", breakpoint("40rem", true)],
    ["md", breakpoint("48rem", true)],
  ]);
  const section = (key: string) => (key === "screens" ? screens : undefined);
  const definition = (name: string, order: string, query: string) =>
    `@stillwind-variant ${name} (group: breakpoint${order}){@media ${query}{@slot;}}` +
    `@custom-variant ${name}{@media ${query}{@slot;}}`;
  const extended = {
    sm: definition(
      "sm",
      ", sort: --breakpoint-*, direction: asc, bare: true",
      "(50rem >= width >= 41rem)",
    ),
    tall: definition("tall", "", "(min-height: 800px)"),
    both: definition("both", "", "(2px >= width), (width >= 3rem)"),
  };
  expect(Object.fromEntries(configuredVariants(section, breakpoints, false))).toEqual(extended);
  // The default `md` variant remains when `screens` replaces the default theme.
  expect(configuredVariants(section, breakpoints, true).get("md")).toContain(
    "@media (width >= 48rem)",
  );
});
