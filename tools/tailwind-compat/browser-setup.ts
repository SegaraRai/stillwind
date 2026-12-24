import { resolve } from "node:path";

import { compileTailwindCss } from "@stillwind-internal/tools-tailwind/compiler";
import { minifyCss } from "@stillwind/native";
import type { TestProject } from "vite-plus/test/node";

import { compileParity } from "./comparison.ts";
import { compileFixtureSource } from "./native-input.ts";
import { stillwindFixtureCss } from "./stillwind-css.ts";

export interface BrowserCssCase {
  name: string;
  properties: string[];
  expected: string;
  actual: string;
  expectedClass: string;
  actualClass: string;
  parent?: string;
  target?: string | string[];
  extra?: string;
  different?: boolean;
}

declare module "vite-plus/test" {
  interface ProvidedContext {
    tailwindCases: BrowserCssCase[];
  }
}

export default async function setup(project: TestProject) {
  const root = resolve(import.meta.dirname, "../..");
  const baseInput =
    '@import "tailwindcss/theme" layer(theme);@import "tailwindcss/utilities" layer(utilities);';
  const cases = [
    {
      name: "scope variants select the utility between root and limit",
      candidates: ["scoped:flex"],
      properties: ["display"],
      input: "@custom-variant scoped { @scope (#parent) to (.stop) { @slot; } }",
    },
    {
      name: "scope variant limits exclude the utility",
      candidates: ["scoped:flex"],
      properties: ["display"],
      input: "@custom-variant scoped { @scope (#parent) to (#probe) { @slot; } }",
    },
    {
      name: "scope variants bind an explicit utility root",
      candidates: ["scoped:flex"],
      properties: ["display"],
      input: "@custom-variant scoped { @scope (#parent &) to (#probe) { @slot; } }",
    },
    {
      name: "scope variants keep nested boundaries",
      candidates: ["scoped:flex"],
      properties: ["display"],
      input: "@custom-variant scoped { @scope (#parent) { @scope (#probe) { @slot; } } }",
    },
    {
      name: "scope variants keep outer limits around nested scopes",
      candidates: ["scoped:flex"],
      properties: ["display"],
      input:
        "@custom-variant scoped { @scope (#parent) to (#probe) { @scope (#probe) { @slot; } } }",
    },
    {
      name: "scope variants retain selectors and conditions inside the boundary",
      candidates: ["scoped:flex"],
      properties: ["display"],
      input:
        "@custom-variant scoped { @scope (#parent) { @supports (display:flex) { &[id=probe] { @slot; } } } }",
    },
    {
      name: "arbitrary shadow composes with blur and color",
      candidates: ["blur-sm", "drop-shadow-[0_1px_2px_rgb(0_0_0/0.25)]", "drop-shadow-red-500"],
      properties: ["filter"],
    },
    {
      name: "rotations and skews combine in one transform",
      candidates: ["rotate-x-6", "rotate-z-12", "skew-x-3"],
      properties: ["transform"],
    },
    {
      name: "a larger breakpoint overrides a stacked smaller breakpoint",
      candidates: ["min-[1px]:motion-safe:p-4", "min-[2px]:p-8"],
      properties: ["padding"],
    },
    {
      name: "transform-cpu inherits unregistered input",
      candidates: ["transform-cpu"],
      properties: ["transform"],
      parent: "--tw-rotate-x:rotateX(30deg)",
    },
    {
      name: "transform-gpu inherits unregistered input",
      candidates: ["transform-gpu"],
      properties: ["transform"],
      parent: "--tw-rotate-x:rotateX(30deg)",
    },
    {
      name: "transform explicitly registers its inputs",
      candidates: ["transform"],
      properties: ["transform"],
      parent: "--tw-rotate-x:rotateX(30deg)",
    },
    {
      name: "ring-offset alone preserves inherited color",
      candidates: ["ring-offset-2"],
      properties: ["--tw-ring-offset-color"],
      parent: "--tw-ring-offset-color:red",
    },
    {
      name: "ring and ring-offset activate support together",
      candidates: ["ring-2", "ring-offset-2"],
      properties: ["box-shadow"],
    },
    {
      name: "theme slot can be overridden by a later layer",
      candidates: ["bg-brand"],
      properties: ["background-color"],
      input: "@theme {--color-brand:red;}",
      extra: "@layer overrides{:root{--color-brand:green}}",
    },
    {
      name: "modern targets preserve theme color overrides with opacity",
      candidates: ["bg-brand/50"],
      properties: ["background-color"],
      input: "@theme {--color-brand:red;}",
      extra: "@layer overrides{:root{--color-brand:blue}}",
      target: ["chrome111", "firefox113", "safari17"],
    },
    {
      name: "modern targets preserve currentcolor opacity",
      candidates: ["bg-current/50"],
      properties: ["background-color"],
      parent: "color:rgb(20 40 60)",
      target: ["chrome111", "firefox113", "safari17"],
    },
    {
      name: "modern targets preserve currentcolor through a runtime color variable",
      candidates: ["bg-(--brand)/50"],
      properties: ["background-color"],
      parent: "--brand:currentcolor;color:rgb(20 40 60)",
      target: ["chrome111", "firefox113", "safari17"],
    },
    {
      name: "modern targets preserve shadow color and opacity composition",
      candidates: ["shadow-md", "shadow-red-500/50"],
      properties: ["box-shadow"],
      target: ["chrome111", "firefox113", "safari17"],
    },
    {
      name: "color compatibility keeps the utility media condition",
      candidates: ["conditional-color"],
      properties: ["background-color"],
      input:
        "@utility conditional-color{@media (width > 99999px){background-color:color-mix(in oklab,var(--color-red-500) 50%,transparent);}}",
    },
    {
      name: "mask initial values survive fallback omission",
      candidates: ["mask-b-from-0"],
      properties: ["mask-image", "mask-composite"],
    },
    {
      name: "empty blur remains an empty value",
      candidates: ["blur-none", "brightness-50"],
      properties: ["filter"],
    },
    {
      name: "theme keyframes deliberately allow layered overrides",
      candidates: ["animate-spin"],
      properties: ["opacity", "transform"],
      extra: "@layer overrides{@keyframes spin{from{opacity:1}to{opacity:0}}}",
      different: true,
    },
  ];
  const payload = [];
  for (const entry of cases) {
    const input = baseInput + (entry.input ?? "");
    const expected = await compileTailwindCss({
      css: input,
      candidates: entry.candidates,
      base: resolve(root, "fixtures/tailwind-v4"),
    });
    const source = `import {style} from 'stillwind/react';style(${JSON.stringify(entry.candidates.join(" "))});`;
    const native = entry.target
      ? compileFixtureSource(source, "src/Parity.tsx", stillwindFixtureCss(input), {
          target: entry.target,
        })
      : compileParity(source, stillwindFixtureCss(input));
    if (native.diagnostics.length) {
      throw new Error(JSON.stringify(native.diagnostics));
    }
    payload.push({
      ...entry,
      expected,
      actual: native.css,
      expectedClass: entry.candidates.join(" "),
      actualClass: native.classes[0].className,
    });
  }
  for (const [name, source, color] of [
    [
      "scope declarations keep zero specificity",
      "#parent{@scope (& > #probe){color:red}}div{color:blue}",
      "blue",
    ],
    [
      "scope limits exclude the limit element",
      "#parent{@scope (&) to (#probe){#probe{color:red}}}div{color:blue}",
      "blue",
    ],
    [
      "scope keeps a missing style ancestor",
      ".missing{@scope (#parent){#probe{color:red}}}#probe{color:blue}",
      "blue",
    ],
    [
      "scope keeps an explicit parent root",
      "#parent{@scope (&){color:green;#probe{color:red}}}",
      "red",
    ],
    [
      "nested scopes keep their outer boundary",
      "@scope (.missing){@scope (#probe){#probe{color:red}}}#probe{color:blue}",
      "blue",
    ],
  ]) {
    payload.push({
      name,
      properties: ["color"],
      expected: `#probe{color:${color}}`,
      actual: minifyCss(source, { include: ["Nesting"] }).css,
      expectedClass: "",
      actualClass: "",
    });
  }
  for (const prefix of ["if(--on):scoped", "scoped:if(--on)"]) {
    for (const active of [false, true]) {
      const native = compileParity(
        `import {style} from 'stillwind/react';style(${JSON.stringify(`${prefix}:flex`)});`,
        stillwindFixtureCss(`${baseInput}@custom-variant scoped { @scope (#parent) { @slot; } }`),
      );
      if (native.diagnostics.length) {
        throw new Error(JSON.stringify(native.diagnostics));
      }
      payload.push({
        name: `${prefix} keeps the computed condition ${active ? "active" : "inactive"}`,
        properties: ["display"],
        expected: `#probe{display:${active ? "flex" : "block"}}`,
        actual: minifyCss(native.css, { include: ["Nesting"] }).css,
        expectedClass: "",
        actualClass: native.classes[0].className,
        extra: active ? "#probe{--on: ;}" : "#probe{--on:initial}",
      });
    }
  }
  project.provide("tailwindCases", payload);
}
