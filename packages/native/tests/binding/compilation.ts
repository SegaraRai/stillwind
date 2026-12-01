import { runInNewContext } from "node:vm";

import { expect, test } from "vite-plus/test";

import { stillwindClassNameObjectRecipe } from "../../../core/src/runtime/formats.ts";
import { sourceUri, cssInput, oneShotInput } from "./support.ts";

/**
 * Registers compilation tests for the selected native or WASM binding.
 *
 * @param bindingSpecifier - Absolute URL of the binding module.
 */
export function registerCompilationContract(bindingSpecifier: string): void {
  test("scope variants bind roots and limits in previews, authored CSS, and modules", async () => {
    const {
      NativeDesignSystemLoader,
      NativeProjectSession,
      compileSource,
      minifyCss,
      renderStylesheet,
    } = await import(bindingSpecifier);
    const definitions =
      "@utility flex{display:flex;}@custom-variant scoped{@scope (.card) to (& .stop){@slot;}}@custom-variant self{@scope (.card &){@slot;}}";
    const css = `${definitions}.authored{@variant scoped{display:flex;}}@stillwind-slot utilities;`;
    const loader = new NativeDesignSystemLoader();
    expect(loader.provide(0, "root.css", css).kind).toBe("complete");
    const query = loader.editorQuery();
    expect(
      minifyCss(query.previewCandidate("scoped:flex")!.replaceAll("&", ".item"), {
        include: ["Nesting"],
      }).css,
    ).toBe("@scope(.card) to (:where(:scope) .stop){.item{display:flex}}");
    for (const candidate of ["not-scoped:flex", "group-scoped:flex", "peer-scoped:flex"]) {
      expect(query.previewCandidate(candidate), candidate).toBeNull();
    }
    const code = 'import {style} from "stillwind/react";export const item=style("scoped:flex");';
    const compiled = compileSource(oneShotInput(code, "scoped.tsx", css));
    expect(compiled.diagnostics).toEqual([]);
    expect(compiled.lintFindings).toEqual([]);
    const result = minifyCss(compiled.css.replaceAll(compiled.classes[0].className, "item"), {
      include: ["Nesting"],
    }).css;
    expect(result).toContain("@scope(.card) to (:where(:scope) .stop){.item{display:flex}}");
    const authored = minifyCss(renderStylesheet("", css), { include: ["Nesting"] }).css;
    expect(authored).toContain("@scope(.card) to (:where(:scope) .stop){.authored{display:flex}}");
    const session = new NativeProjectSession(loader, false);
    session.compile([
      {
        kind: "direct",
        moduleId: "scoped.tsx",
        document: {
          uri: sourceUri("scoped.tsx"),
          code,
          format: "jsx",
          sourceMapSource: "scoped.tsx",
        },
        syntax: { language: "tsx", moduleKind: "module" },
      },
    ]);
    const module = minifyCss(session.moduleCss("scoped.tsx").css, { include: ["Nesting"] }).css;
    expect(module).toContain("@scope(.card) to (:where(:scope) .stop)");
    expect(module).not.toContain(".authored");
    const conditional = String.raw`@stillwind-variant if\(*\) (value: [if-condition]) { @stillwind-intrinsic builtin-if-variant; }`;
    for (const prefix of ["if(--on):scoped", "scoped:if(--on)"]) {
      const guarded = compileSource(
        oneShotInput(
          `import {style} from "stillwind/react";export const item=style("${prefix}:flex");`,
          "guarded.tsx",
          `${conditional}${definitions}@stillwind-slot utilities;`,
        ),
      );
      expect(guarded.diagnostics).toEqual([]);
      expect(guarded.css).toContain("@scope (.card)");
      expect(guarded.css).toContain("--on");
    }
    expect(
      minifyCss(query.previewCandidate("self:flex")!.replaceAll("&", ".item"), {
        include: ["Nesting"],
      }).css,
    ).toBe("@scope(.card .item){:where(:scope){display:flex}}");
    for (const candidate of ["[@scope(.card)]:flex", "[@scope(:is(.card,::before))]:flex"]) {
      const preview = query.previewCandidate(candidate);
      expect(preview, candidate).not.toBeNull();
      expect(
        minifyCss(preview!.replaceAll("&", ".item"), {
          include: ["Nesting"],
        }).css,
      ).toBe("@scope(.card){.item{display:flex}}");
    }
  });

  test("authored scopes keep declaration roots and ancestor constraints", async () => {
    const { renderStylesheet, minifyCss } = await import(bindingSpecifier);
    const css = ".parent{@scope (.from) to (& .stop){color:red;.item{display:flex}}}";
    const rendered = renderStylesheet("", `${css} @stillwind-slot utilities;`);
    expect(rendered).toContain(":where(:scope){color:red;");
    const result = minifyCss(rendered, { include: ["Nesting"] });
    expect(result.css).toContain("@scope(.parent .from) to (:where(:scope) .stop)");
    expect(result.css).toContain(".item{display:flex}");
    expect(result.warnings).toEqual([]);
  });

  test("color mixes without an interpolation method retain their authored value", async () => {
    const { NativeDesignSystemLoader } = await import(bindingSpecifier);
    for (const value of [
      "color-mix(currentcolor 50%,transparent)",
      "color-mix(var(--external),red)",
      "color-mix(var(--brand))",
      "color-mix(currentcolor,red,blue)",
      "color-mix(in)",
    ]) {
      const loader = new NativeDesignSystemLoader();
      loader.provide(
        0,
        "root.css",
        `@utility probe { color:${value}; } @stillwind-slot utilities;`,
      );
      expect(loader.editorQuery().previewCandidate("probe"), value).toBe(`&{color:${value};}`);
    }
  });

  test("pseudo-element utilities omit impossible nested branches and retain valid selectors", async () => {
    const { NativeDesignSystemLoader } = await import(bindingSpecifier);
    const loader = new NativeDesignSystemLoader();
    loader.provide(
      0,
      "root.css",
      `@stillwind-variant selection { & ::selection, &::selection { @slot; } }
@stillwind-variant hover { &:hover { @slot; } }
@stillwind-variant mixed { &::selection, &:hover { @slot; } }
@utility children { color:blue; & > * { color:red; } }
@utility branches { & > *, & { color:green; } }
@utility descendants { & > * { color:red; } }
@stillwind-slot utilities;`,
    );
    const query = loader.editorQuery();
    for (const [candidate, expected] of [
      ["selection:children", "& ::selection, &::selection{color:blue;}"],
      ["selection:descendants", ""],
      ["selection:branches", "& ::selection,&::selection{color:green;}"],
      ["mixed:descendants", "&:hover > *{color:red;}"],
      ["hover:descendants", "&:hover > *{color:red;}"],
    ]) {
      expect(query.previewCandidate(candidate), candidate).toBe(expected);
    }
  });

  test("browser targets retain color fallbacks unless every target supports the value", async () => {
    const { NativeDesignSystemLoader, compileSource } = await import(bindingSpecifier);
    const css =
      "@theme{--color-brand:red;}:root,:host{@stillwind-slot theme;}@utility tone{color:--compat-color(var(--color-brand),50%);}@utility current{color:--compat-color(currentcolor,50%);}@utility alpha{color:--compat-color(red,var(--opacity));}@utility authored{@supports (color:color-mix(in oklab,red,red)){color:color-mix(in oklab,var(--external) 50%,transparent);}}@stillwind-slot utilities;";
    for (const [target, fallback, alphaFallback] of [
      [undefined, true, true],
      [[], true, true],
      [["chrome110"], true, true],
      [["safari16.1"], true, true],
      [["safari16.2"], true, false],
      [["chrome111", "safari16.5"], true, false],
      [["chrome111", "firefox113", "safari17"], false, false],
    ] as const) {
      const options = {
        target: target && [...target],
      };
      const loader = new NativeDesignSystemLoader(options);
      loader.provide(0, "root.css", css);
      const query = loader.editorQuery();
      for (const candidate of ["tone", "current"]) {
        const preview = query.previewCandidate(candidate);
        expect(preview).toContain("color-mix(in oklab");
        expect(preview?.includes("@supports")).toBe(fallback);
      }
      expect(query.previewCandidate("alpha")?.includes("@supports")).toBe(alphaFallback);
      expect(query.previewCandidate("authored")).toContain("@supports");
      const output = compileSource(
        oneShotInput(
          'import {style} from "stillwind/react";export const tone=style("tone");export const current=style("current");',
          "targets.tsx",
          css,
        ),
        options,
      );
      expect(output.diagnostics).toEqual([]);
      expect(output.css.includes("@supports")).toBe(fallback);
    }
    expect(
      () =>
        new NativeDesignSystemLoader({
          target: ["unknown1"],
        }),
    ).toThrow("invalid browser target");
  });

  test("all stylesheet outputs retain development naming fallbacks and fatal render reports", async () => {
    const { NativeDesignSystemLoader, NativeProjectSession } = await import(bindingSpecifier);
    const loader = new NativeDesignSystemLoader();
    loader.provide(
      0,
      "theme.css",
      "@utility flex {display:flex;} @layer { .authored { color:red; } @stillwind-slot utilities; }",
      sourceUri("theme.css"),
      "theme.css",
    );
    const naming = {
      layerName: () => {
        throw new Error("layer rejected");
      },
    };
    const session = new NativeProjectSession(loader, false, "development", naming);
    session.compile([
      {
        kind: "direct",
        moduleId: "entry.tsx",
        document: {
          uri: sourceUri("entry.tsx"),
          sourceMapSource: "entry.tsx",
          format: "jsx",
          code: 'import {style} from "stillwind/react"; export const card=style("flex");',
        },
        syntax: {
          language: "tsx",
          moduleKind: "module",
        },
      },
    ]);
    const base = session.baseCss();
    expect(base.rejectedNames).toHaveLength(1);
    expect(base.rejectedNames[0]).toMatchObject({
      reason: expect.stringContaining("layer rejected"),
      substituted: true,
    });
    const selection = {
      modules: ["entry.tsx"],
      coverage: { kind: "observed" },
      placement: "document",
    };
    for (const output of [
      session.css(),
      session.baseCssWithMap(),
      session.moduleCss("entry.tsx"),
      session.planStylesheet(selection),
      session.planStylesheet({
        ...selection,
        placement: "carrier",
      }),
      session.planStylesheet({
        ...selection,
        coverage: {
          kind: "complete",
          target: "app",
          revision: "1",
        },
      }),
    ]) {
      expect(output.css).toContain("@layer");
      expect(output.rejectedNames).toEqual(base.rejectedNames);
    }
    const layer = /@layer (sw-anon-[\w-]+)\{/.exec(base.css)?.[1];
    expect(layer).toBeTruthy();
    session.reserveAuthoredCss("authored.css", `@layer ${layer};`);
    for (const render of [() => session.css(), () => session.planStylesheet(selection)]) {
      try {
        render();
        expect.fail("Expected a generated layer collision");
      } catch (error) {
        expect(error).toMatchObject({
          rejectedNames: base.rejectedNames,
        });
        expect(String(error)).toMatch(/collision|collid/i);
      }
    }
    const release = new NativeProjectSession(loader, false, "release", naming);
    expect(() => release.baseCss()).toThrow(/layer rejected/);
  });

  test("composition analysis agrees across bindings and refreshes transitive dependents", async () => {
    const {
      compileSource,
      compileProject,
      NativeDesignSystemLoader,
      NativeProjectSession,
      summarizeSource,
    } = await import(bindingSpecifier);
    const css =
      "@utility pad { padding:1px; } @utility alt { padding:2px; } @utility ink { color:red; } @stillwind-slot utilities;";
    const prepared = (code: string, moduleId: string) => ({
      kind: "direct",
      moduleId,
      document: {
        uri: sourceUri(moduleId),
        code,
        format: "jsx",
        sourceMapSource: sourceUri(moduleId),
      },
      syntax: {
        language: "tsx",
        moduleKind: "unambiguous",
      },
    });
    const directCode =
      "import {style} from 'stillwind/react'; const a=style('pad',flag&&'ink'); const b=style('alt'); export const x=style(a,b);";
    const loader = new NativeDesignSystemLoader();
    expect(loader.provide(0, "root", css, sourceUri("root")).kind).toBe("complete");
    const session = new NativeProjectSession(loader, true);
    const codes = (output: import("../../binding.js").BindingOutput) =>
      output.lintFindings.map((finding) => finding.rule);
    const direct = prepared(directCode, "direct.tsx");
    const outputs = [
      compileSource(oneShotInput(directCode, direct.moduleId, css)),
      compileProject([direct], cssInput(css)).modules[0],
      session.compile([direct]).modules[0],
    ];
    for (const output of outputs) {
      expect(output.diagnostics).toStrictEqual([]);
      expect(codes(output)).toStrictEqual(["ambiguous-style-base-order"]);
    }
    const baseCode = "import {style} from 'stillwind/react'; export const base=style('pad');";
    const middleCode =
      "import {style} from 'stillwind/react'; import {base} from './base'; export const middle=style(base);";
    const appCode =
      "import {style} from 'stillwind/react'; import {middle} from './middle'; const other=style('alt'); export const x=style(middle,other);";
    const exported = (code: string, module: string, name: string) => {
      const entry = summarizeSource(code, module, "tsx", "unambiguous").exports.find(
        (entry: import("../../binding.js").NativeExport) => entry.name === name,
      );
      expect(entry).toBeDefined();
      return entry.value;
    };
    const withBase = (code: string, module: string, binding: string, value: unknown) => ({
      ...prepared(code, module),
      typeFacts: [
        {
          start: code.lastIndexOf(binding),
          end: code.lastIndexOf(binding) + binding.length,
          value,
        },
      ],
    });
    const base = prepared(baseCode, "base.tsx");
    const middle = withBase(
      middleCode,
      "middle.tsx",
      "base",
      exported(baseCode, base.moduleId, "base"),
    );
    const app = withBase(
      appCode,
      "app.tsx",
      "middle",
      exported(middleCode, middle.moduleId, "middle"),
    );
    for (const output of [
      compileProject([base, middle, app], cssInput(css)),
      compileProject([app, middle, base], cssInput(css)),
      session.compile([base, middle, app]),
      new NativeProjectSession(loader, true).compile([app, middle, base]),
    ]) {
      for (const module of output.modules) {
        expect(module.diagnostics).toStrictEqual([]);
      }
      expect(
        codes(
          output.modules.find(
            (module: import("../../binding.js").ProjectModuleOutput) =>
              module.moduleId === app.moduleId,
          ),
        ),
      ).toStrictEqual(["interfering-imported-style-base"]);
    }
    expect(
      JSON.stringify(
        session
          .diagnosticBatches()
          .find(
            (batch: import("../../binding.js").NativeDiagnosticBatch) =>
              batch.module === app.moduleId,
          ),
      ),
    ).toContain("interfering-imported-style-base");
    expect(
      session.compile([prepared(`${baseCode}}`, base.moduleId)]).modules[0].diagnostics,
    ).not.toStrictEqual([]);
    expect(
      JSON.stringify(
        session
          .diagnosticBatches()
          .find(
            (batch: import("../../binding.js").NativeDiagnosticBatch) =>
              batch.module === app.moduleId,
          ),
      ),
    ).not.toContain("interfering-imported-style-base");
    expect(session.compile([base]).modules[0].diagnostics).toStrictEqual([]);
    expect(
      JSON.stringify(
        session
          .diagnosticBatches()
          .find(
            (batch: import("../../binding.js").NativeDiagnosticBatch) =>
              batch.module === app.moduleId,
          ),
      ),
    ).toContain("interfering-imported-style-base");
    expect(
      session.compile([prepared(baseCode.replace("'pad'", "'ink'"), base.moduleId)]).modules[0]
        .diagnostics,
    ).toStrictEqual([]);
    const batches = session.diagnosticBatches();
    const appBatch = batches.find(
      (batch: import("../../binding.js").NativeDiagnosticBatch) => batch.module === app.moduleId,
    );
    expect(appBatch).toBeDefined();
    expect(JSON.stringify(appBatch)).not.toContain("interfering-imported-style-base");
    expect(session.remove(base.moduleId)).toBe(true);
    expect(
      JSON.stringify(
        session
          .diagnosticBatches()
          .find(
            (batch: import("../../binding.js").NativeDiagnosticBatch) =>
              batch.module === app.moduleId,
          ),
      ),
    ).not.toContain("interfering-imported-style-base");
  });

  test("minifyCss exposes final CSS processing and separate source maps", async () => {
    const { minifyCss } = await import(bindingSpecifier);
    const result = minifyCss(".a { color: red; &:hover { color: blue } } .unused { width: 1px }", {
      filename: "asset.css",
      targets: {
        chrome: 100 << 16,
      },
      unusedSymbols: ["unused"],
      sourceMap: true,
      includeSourcesContent: false,
    });
    expect(result.css).not.toContain("&");
    expect(result.css).not.toContain("unused");
    expect(result.css).not.toContain("sourceMappingURL");
    const map = JSON.parse(result.sourceMap);
    expect(map.version).toBe(3);
    expect(map.sources).toContain("asset.css");
    expect(map.sourcesContent).toBe(undefined);
    expect(result.warnings).toStrictEqual([]);
    expect(minifyCss(".a { color: red } ").css).toContain(".a{color:red}");
  });

  test("minifyCss forwards input maps, features, recovery, and option errors", async () => {
    const { minifyCss } = await import(bindingSpecifier);
    const inputSourceMap = JSON.stringify({
      version: 3,
      sources: ["original.tsx"],
      sourcesContent: ["original source"],
      names: [],
      mappings: "AAEE",
    });
    const result = minifyCss(".a { color: red; &:hover { color: blue } }", {
      include: ["Nesting"],
      sourceMap: true,
      inputSourceMap,
    });
    expect(result.css).not.toContain("&");
    expect(JSON.parse(result.sourceMap).sources).toContain("original.tsx");
    const preserved = minifyCss(".a { &:hover { color: blue } }", {
      targets: {
        chrome: 100 << 16,
      },
      exclude: ["Nesting"],
    });
    expect(preserved.css).toContain("&");
    expect(() => minifyCss(".a { color red }")).toThrow(/CSS parse failed/);
    expect(
      minifyCss(".a { color red }", {
        errorRecovery: true,
      }).warnings.length,
    ).toBeGreaterThan(0);
    expect(() => minifyCss("", { include: ["Typo"] })).toThrow(/unknown CSS feature/);
    expect(() => minifyCss("", { inputSourceMap })).toThrow(/requires source_map/);
  });

  test("naming callbacks preserve Unicode identities and names across session calls", async () => {
    const { NativeDesignSystemLoader, NativeProjectSession } = await import(bindingSpecifier);
    const moduleId = "部品/🧭.tsx";
    for (const name of ["小", "abcdefgh", "abcdefghijklmnop", "名称".repeat(20)]) {
      const loader = new NativeDesignSystemLoader();
      loader.provide(0, "theme.css", "@utility flex {display:flex;} @stillwind-slot utilities;");
      const seen: string[] = [];
      const naming: import("../../binding.js").NativeIdentifierNaming = {
        utilityClass: (context) => {
          seen.push(context.module);
          return name;
        },
      };
      const session = new NativeProjectSession(loader, false, undefined, naming);
      for (const suffix of ["", "\n// edited source"]) {
        const output = session.compile([
          {
            kind: "direct",
            moduleId,
            document: {
              uri: sourceUri(moduleId),
              format: "jsx",
              code: `import {style} from 'stillwind/react'; export const card=style('flex');${suffix}`,
            },
            syntax: {
              language: "tsx",
              moduleKind: "module",
            },
          },
        ]);
        expect(output.modules[0].diagnostics).toEqual([]);
        expect(
          output.modules[0].symbols.find(
            (symbol: import("../../binding.js").NativeGeneratedSymbol) => symbol.kind === "class",
          ),
        ).toMatchObject({ name, sourceKind: "module", sourceId: moduleId });
        expect(output.modules[0].code).toContain(name);
      }
      expect(seen).toEqual([moduleId, moduleId]);
    }
  });

  test("Recipe recovery preserves selection and omits complete invalid compounds", async () => {
    const { compileSource } = await import(bindingSpecifier);
    const css =
      "@utility a {color:red;} @utility b {color:blue;} @utility c {color:green;} @utility d {color:yellow;} @stillwind-slot utilities;";
    const evaluate = (code: string): ReturnType<typeof stillwindClassNameObjectRecipe> =>
      runInNewContext(`${code.replace(/^import[^;]+;/gm, "")}\nchoose;`, {
        stillwindClassNameObjectRecipe,
      });
    const selectedColors = (
      code: string,
      css: string,
      selection: Readonly<Record<string, unknown>>,
    ) => {
      const colors = new Map(
        [...css.matchAll(/\.([\w-]+)\{color:([^;]+);\}/g)].map((match) => [match[1], match[2]]),
      );
      const props = evaluate(code)(selection);
      if (typeof props.className !== "string") {
        expect.fail("Expected classes from supported recipe values");
      }
      return props.className.split(" ").map((name) => colors.get(name));
    };
    const source = `import {style} from 'stillwind/react';
      const fail=()=>{throw new Error('omitted input was evaluated');};
      const choose=style.recipe('a', {
        [fail()]: style('c'), ...fail(),
        variants: {tone: {on: style('c'), off: 'b'}},
        defaultVariants: {tone: 'off', missing: fail()},
        compoundVariants: [,
          {missing: 'on', class: 'c'},
          {...fail(), class: 'c'},
          {tone: 'absent', class: 'c'},
          {tone: 'on', class: 'd'}
        ]
      });`;
    let baselineCss: string | undefined;
    for (const severity of ["deny", "warn", "off"]) {
      const output = compileSource(oneShotInput(source, "recipe-recovery.ts", css), {
        lint: { invalidRecipeInput: severity, invalidRecipeConfig: severity },
      });
      expect(output.diagnostics).toStrictEqual([]);
      baselineCss ??= output.css;
      expect(output.css).toBe(baselineCss);
      expect(output.css).not.toContain("color:green");
      for (const [selection, colors] of [
        [{}, ["red", "blue"]],
        [{ tone: "on" }, ["red", "yellow"]],
        [{ tone: "off" }, ["red", "blue"]],
        [{ tone: null }, ["red"]],
      ] as const) {
        expect(selectedColors(output.code, output.css, selection)).toStrictEqual(colors);
      }
      expect(
        output.reports.every(
          (report: { severity: string }) =>
            report.severity === (severity === "deny" ? "error" : "warning"),
        ),
      ).toBe(true);
      if (severity === "off") {
        expect(output.reports).toStrictEqual([]);
      } else {
        expect(
          new Set(output.reports.map((report: { code: string }) => report.code)),
        ).toStrictEqual(new Set(["invalid-recipe-config", "invalid-recipe-input"]));
      }
    }
    const suppressed = compileSource(
      oneShotInput(
        `// swlint-disable invalid-recipe-config, invalid-recipe-input\n${source}`,
        "recipe-recovery.ts",
        css,
      ),
    );
    expect(suppressed.reports).toStrictEqual([]);
    expect(selectedColors(suppressed.code, suppressed.css, { tone: "on" })).toStrictEqual([
      "red",
      "yellow",
    ]);
  });
}
