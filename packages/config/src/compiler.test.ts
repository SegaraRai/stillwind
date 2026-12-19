import { expect, test } from "vite-plus/test";

import {
  normalizeCompilerConfig,
  validateCompilerConfig,
  type BaseConfig,
  type TailwindConfig,
} from "./compiler.ts";

test.each([null, [], { sort: [] }, { naming: [] }])(
  "compiler options require objects: %j",
  (value) => {
    expect(() => validateCompilerConfig(value)).toThrow("must be an object");
  },
);

test("compiler normalization applies defaults and retains lint options", () => {
  expect(
    normalizeCompilerConfig({
      lint: {
        rules: {
          "prefer-canonical-utilities": {
            pxToRem: false,
          },
          "unknown-utility": "deny",
        },
      },
    }),
  ).toMatchObject({
    utilityOrder: "authored",
    hashLength: 5,
    rootFontSize: 16,
    lint: {
      rules: {
        "prefer-canonical-utilities": {
          severity: "warn",
          pxToRem: false,
        },
        "unknown-utility": "deny",
      },
    },
  });
});

test("root font size accepts positive finite numbers", () => {
  expect(
    normalizeCompilerConfig({
      rootFontSize: 20.5,
    }).rootFontSize,
  ).toBe(20.5);
  for (const rootFontSize of [0, -1, Number.NaN, Number.POSITIVE_INFINITY, "16"]) {
    expect(() =>
      validateCompilerConfig({
        rootFontSize,
      }),
    ).toThrow("config.rootFontSize");
  }
});

test("browser targets normalize to an owned list and reject unsupported syntax", () => {
  expect(normalizeCompilerConfig({}).target).toEqual([]);
  expect(normalizeCompilerConfig({ target: "chrome111" }).target).toEqual(["chrome111"]);
  const target = ["firefox113", "safari17"];
  const normalized = normalizeCompilerConfig({ target });
  target[0] = "firefox112";
  expect(normalized.target).toEqual(["firefox113", "safari17"]);
  for (const target of [
    "chrome",
    "es2022",
    "safari16..2",
    "chrome65536",
    ["chrome111", "unknown1"],
  ]) {
    expect(() => validateCompilerConfig({ target })).toThrow("config.target");
  }
});

test("false disables all sorting targets and remains disabled after normalization", () => {
  const normalized = normalizeCompilerConfig({
    sort: false,
  });
  expect(normalized.sort).toEqual({
    stringLiterals: false,
    arrays: false,
    applyUtilities: false,
    applyStatements: false,
    variantBlocks: false,
  });
  expect(normalizeCompilerConfig(normalized).sort).toEqual(normalized.sort);
});

test.each([
  {
    lint: true,
  },
  {
    sort: true,
  },
])("only false disables a configuration: %j", (config) => {
  expect(() => validateCompilerConfig(config)).toThrow();
});

test("sorting targets are validated independently of lint reporting", () => {
  const config = {
    lint: {
      rules: {
        "prefer-sorted-utilities": "off",
      },
    },
    sort: {
      stringLiterals: false,
      arrays: true,
      applyUtilities: false,
      applyStatements: true,
      variantBlocks: true,
    },
  } satisfies BaseConfig;
  expect(() => validateCompilerConfig(config)).not.toThrow();
  expect(normalizeCompilerConfig(config).sort).toMatchObject(config.sort);
  expect(() =>
    validateCompilerConfig({
      sort: {
        arrays: "yes",
      },
    }),
  ).toThrow();
});

test("Tailwind settings accept configurations and promises with one important value", () => {
  const tailwind: TailwindConfig = {
    darkMode: "class",
    plugins: [() => {}],
  };
  expect(() =>
    validateCompilerConfig({
      tailwind,
      important: true,
    }),
  ).not.toThrow();
  expect(() =>
    validateCompilerConfig({
      tailwind: Promise.resolve({
        important: true,
      }),
      important: "#app",
    }),
  ).not.toThrow();
  expect(
    normalizeCompilerConfig({
      tailwind,
      important: "#app",
    }),
  ).toMatchObject({
    tailwind,
    important: "#app",
  });
  for (const value of [[], "tailwind.config.js"]) {
    expect(() =>
      validateCompilerConfig({
        tailwind: value,
      }),
    ).toThrow("config.tailwind");
  }
  for (const important of [false, " "]) {
    expect(() =>
      validateCompilerConfig({
        important,
      }),
    ).toThrow("config.important");
  }
  expect(() =>
    validateCompilerConfig({
      tailwind: {
        important: "#app",
      },
      important: true,
    }),
  ).toThrow("config.important: must not be set together with tailwind.important");
});

test("source locations default to prefixed names and false disables each name", () => {
  expect(normalizeCompilerConfig({}).sourceLocations).toEqual({
    property: "--sw-source",
    attribute: "data-stillwind-source",
  });
  expect(normalizeCompilerConfig({ prefix: "--app-" }).sourceLocations.property).toBe(
    "--app-source",
  );
  expect(
    normalizeCompilerConfig({ sourceLocations: { property: false, attribute: "data-src" } })
      .sourceLocations,
  ).toEqual({ property: false, attribute: "data-src" });
  const disabled = normalizeCompilerConfig({ sourceLocations: false });
  expect(disabled.sourceLocations).toEqual({ property: false, attribute: false });
  expect(normalizeCompilerConfig(disabled).sourceLocations).toEqual(disabled.sourceLocations);
});

test("source location names must be safe custom properties and data attributes", () => {
  for (const property of ["source", "--", "--a b", "--a\\:b", true]) {
    expect(() => validateCompilerConfig({ sourceLocations: { property } })).toThrow(
      "config.sourceLocations.property",
    );
  }
  for (const attribute of ["source", "data-", "data-Source", "aria-source", true]) {
    expect(() => validateCompilerConfig({ sourceLocations: { attribute } })).toThrow(
      "config.sourceLocations.attribute",
    );
  }
  expect(() => validateCompilerConfig({ sourceLocations: true })).toThrow("config.sourceLocations");
});
