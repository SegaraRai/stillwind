import { workspaceFmtOptions } from "@stillwind-internal/tools-workspace/format";
import { rustCache, testCache } from "@stillwind-internal/tools-workspace/task-cache";
import { defineConfig } from "vite-plus";

export default defineConfig(({ mode }) => ({
  fmt: {
    ...workspaceFmtOptions,
    ignorePatterns: [
      "apps/play/examples/**",
      "crates/test-support/assets/*.css",
      "packages/core/docs/**",
      "packages/native/binding.d.ts",
    ],
  },
  lint: {
    categories: {
      correctness: "error",
    },
    ignorePatterns: [
      "apps/fixtures-viewer/public/fixtures.json",
      "fixtures/projects/*/expected/**",
      "packages/native/binding.d.ts",
    ],
    options: {
      denyWarnings: true,
      reportUnusedDisableDirectives: "error",
      typeAware: true,
    },
    rules: {
      curly: "error",
      eqeqeq: [
        "error",
        "always",
        {
          null: "ignore",
        },
      ],
      "no-unused-vars": [
        "error",
        {
          args: "all",
          argsIgnorePattern: "^_",
          caughtErrors: "all",
          ignoreRestSiblings: true,
          vars: "all",
        },
      ],
      "no-var": "error",
      "prefer-const": "error",
      // `void value;` marks values that compile-only type contracts declare as used, and
      // evaluates a property getter in the playground sandbox. Neither discards a call result.
      "typescript/no-meaningless-void-operator": "off",
    },
  },
  test: {
    projects:
      mode === "wasm"
        ? [
            "e2e/harness/vite.browser.config.ts",
            "packages/config/vite.config.ts",
            "packages/native/vite.config.ts",
          ]
        : mode === "browser"
          ? [
              "e2e/css/vite.browser.config.ts",
              "packages/vscode-extension/vite.config.ts",
              "tools/tailwind-compat/vite.browser.config.ts",
            ]
          : [
              "apps/logo-editor/vite.config.ts",
              "apps/play/vite.config.ts",
              "apps/website/vite.config.ts",
              "benchmarks/vite.config.ts",
              "e2e/harness/vite.config.ts",
              "packages/analysis/vite.config.ts",
              "packages/cli/vite.config.ts",
              "packages/config/vite.config.ts",
              "packages/core/vite.config.ts",
              "packages/host/vite.config.ts",
              "packages/integration/vite.config.ts",
              "packages/language-server/vite.config.ts",
              "packages/native/vite.config.ts",
              "packages/prettier-plugin/vite.config.ts",
              "packages/projection/vite.config.ts",
              "packages/vscode-extension/vite.config.ts",
              "plugins/iconify/vite.config.ts",
              "tools/builtin-css/vite.config.ts",
              "tools/site-html/vite.config.ts",
              "tools/sites/vite.config.ts",
              "tools/tailwind-compat/vite.config.ts",
              "tools/tailwind/vite.config.ts",
            ],
  },
  run: {
    tasks: {
      // generate
      generate: {
        command: "",
        dependsOn: [
          "@stillwind-internal/tools-workspace#generate:license-copies",
          "@stillwind-internal/tools-workspace#generate:lint-config",
          "@stillwind-internal/tools-tailwind#generate:fixtures:tailwind-order",
          "@stillwind-internal/tools-tailwind#generate:tailwind-banner",
          "@stillwind/native#generate:rust-licenses",
          "generate:builtin-css",
          "generate:fixtures:projects",
          "generate:fixtures:tailwind",
          "generate:tailwind-order",
          "generate:webref",
        ],
      },
      "generate:fixtures:projects": {
        command: "",
        dependsOn: ["@stillwind-internal/tools-projects#generate:fixtures:projects"],
      },
      "generate:builtin-css": {
        command: "",
        dependsOn: ["@stillwind-internal/tools-builtin-css#generate:builtin-css"],
      },
      "generate:fixtures:tailwind": {
        command: "",
        dependsOn: ["@stillwind-internal/tools-tailwind#generate:fixtures:tailwind"],
      },
      "generate:tailwind-order": {
        command: "",
        dependsOn: ["@stillwind-internal/tools-tailwind#generate:tailwind-order"],
      },
      "generate:webref": {
        command: "",
        dependsOn: ["@stillwind-internal/tools-webref#generate:webref"],
      },
      // build
      build: {
        command: "",
        dependsOn: [
          "@stillwind/cli#build",
          "@stillwind/host#build",
          "@stillwind/integration#build",
          "@stillwind/native#build",
          "@stillwind/native#collect:local",
          "@stillwind/native#typecheck",
          "@stillwind/projection#build",
          "prettier-plugin-stillwind#build",
          "stillwind#build",
        ],
      },
      // dev
      "dev:play": "vp run @stillwind-internal/apps-play#dev",
      "dev:web": "vp run @stillwind-internal/apps-website#dev",
      // fmt
      fmt: {
        command: "",
        dependsOn: ["fmt:js", "fmt:rust", "@stillwind-internal/apps-play#fmt:examples"],
      },
      "fmt:check": {
        command: "",
        dependsOn: [
          "fmt:js:check",
          "fmt:rust:check",
          "@stillwind-internal/apps-play#fmt:stillwind:check",
          "@stillwind-internal/apps-website#fmt:stillwind:check",
        ],
      },
      "fmt:js": {
        command: "vp fmt",
        cache: false,
        dependsOn: [
          "@stillwind-internal/apps-play#fmt:stillwind",
          "@stillwind-internal/apps-website#fmt:stillwind",
        ],
      },
      "fmt:js:check": {
        command: "vp fmt --check",
      },
      "fmt:rust": {
        command: "cargo fmt --all",
        cache: false,
      },
      "fmt:rust:check": {
        command: "cargo fmt --all --check",
      },
      // lint
      lint: {
        command: "",
        dependsOn: [
          "lint:js",
          "lint:rust",
          "@stillwind-internal/apps-play#lint:stillwind",
          "@stillwind-internal/apps-website#lint:stillwind",
        ],
      },
      "lint:js": {
        // Type-aware lint needs permission to run the Astro content mapper in both site tsconfigs.
        command: "TSRS_LINT_RUN_EXTERNAL_CODE=1 vp lint",
        dependsOn: [
          "@stillwind-internal/e2e-nuxt4-vue3#generate:types",
          "@stillwind-internal/e2e-sveltekit2-svelte5#generate:types",
          "@stillwind-internal/e2e-sveltekit3-svelte5#generate:types",
          "@stillwind/cli#build",
          "@stillwind/host#build",
          "@stillwind/integration#build",
          "@stillwind/native#build",
          "@stillwind/plugin-iconify#build",
          "@stillwind/projection#build",
          "prettier-plugin-stillwind#build",
          "stillwind#build",
        ],
      },
      "lint:rust": {
        command: "cargo clippy --workspace --all-targets -- -D warnings",
        cache: rustCache,
        dependsOn: [
          "@stillwind-internal/tools-tailwind#check:generated:tailwind-order",
          "@stillwind-internal/tools-webref#check:generated:webref",
        ],
      },
      // check
      check: {
        command: "",
        dependsOn: [
          "fmt:check",
          "lint",
          "typecheck",
          "check:generated",
          "@stillwind-internal/apps-play#check:examples",
        ],
      },
      "check:generated": {
        command: "",
        dependsOn: [
          "@stillwind-internal/tools-workspace#check:generated:license-copies",
          "@stillwind-internal/tools-workspace#check:generated:lint-config",
          "@stillwind-internal/tools-builtin-css#check:generated:builtin-css",
          "@stillwind-internal/tools-tailwind#check:generated:fixtures:tailwind-order",
          "@stillwind-internal/tools-tailwind#check:generated:fixtures:tailwind",
          "@stillwind-internal/tools-tailwind#check:generated:tailwind-order",
          "@stillwind-internal/tools-tailwind#check:generated:tailwind-banner",
          "@stillwind-internal/tools-webref#check:generated:webref",
          "@stillwind/native#check:generated:rust-licenses",
        ],
      },
      // typecheck
      "typecheck:root": {
        command: "tsc --noEmit",
      },
      typecheck: {
        command: "",
        dependsOn: [
          "typecheck:root",
          "@stillwind-internal/apps-fixtures-viewer#typecheck",
          "@stillwind-internal/apps-logo-editor#typecheck",
          "@stillwind-internal/apps-play#typecheck",
          "@stillwind-internal/apps-website#typecheck",
          "@stillwind-internal/benchmarks#typecheck",
          "@stillwind-internal/e2e-harness#typecheck:fixtures",
          "@stillwind-internal/e2e-harness#typecheck",
          "@stillwind-internal/e2e-iconify-plugin#typecheck",
          "@stillwind-internal/e2e-play#typecheck",
          "@stillwind-internal/e2e-tailwind-plugins#typecheck",
          "@stillwind-internal/tools-builtin-css#typecheck",
          "@stillwind-internal/tools-fixture-css#typecheck",
          "@stillwind-internal/tools-projects#typecheck",
          "@stillwind-internal/tools-site-html#typecheck",
          "@stillwind-internal/tools-sites#typecheck",
          "@stillwind-internal/tools-tailwind-compat#typecheck",
          "@stillwind-internal/tools-tailwind#typecheck",
          "@stillwind-internal/tools-webref#typecheck",
          "@stillwind-internal/tools-workspace#typecheck",
          "@stillwind/analysis#typecheck",
          "@stillwind/cli#typecheck",
          "@stillwind/config#typecheck",
          "@stillwind/host#typecheck",
          "@stillwind/integration#typecheck",
          "@stillwind/language-server#typecheck",
          "@stillwind/native#typecheck",
          "@stillwind/plugin-iconify#typecheck",
          "@stillwind/projection#typecheck",
          "prettier-plugin-stillwind#typecheck",
          "@stillwind/vscode-extension#typecheck",
          "stillwind#typecheck",
        ],
      },
      // prepare publish
      "prepare-publish": {
        command: "",
        dependsOn: [
          "@stillwind/analysis#build",
          "@stillwind/cli#build",
          "@stillwind/config#build",
          "@stillwind/host#build",
          "@stillwind/integration#build",
          "@stillwind/language-server#build",
          "@stillwind/native#collect:local",
          "@stillwind/native#prepare-publish",
          "@stillwind/plugin-iconify#build",
          "@stillwind/projection#build",
          "@stillwind/vscode-extension#build",
          "prettier-plugin-stillwind#build",
          "stillwind#prepare-publish",
        ],
      },
      // verify
      verify: {
        command: "",
        dependsOn: ["check", "test"],
      },
      "verify:sites": {
        command: "",
        dependsOn: ["verify:sites:build", "@stillwind-internal/e2e-play#test:e2e"],
      },
      "verify:sites:build": {
        command: "",
        dependsOn: ["verify:sites:website", "verify:sites:play"],
      },
      "verify:sites:website": {
        command: "",
        dependsOn: [
          "@stillwind-internal/apps-website#fmt:stillwind:check",
          "@stillwind-internal/apps-website#lint:stillwind",
          "@stillwind-internal/apps-website#test",
          "@stillwind-internal/tools-sites#check:urls:website",
          "@stillwind-internal/tools-sites#prepare:website",
          "@stillwind-internal/tools-site-html#test",
          "@stillwind-internal/tools-site-html#typecheck",
          "@stillwind-internal/tools-sites#test",
          "@stillwind-internal/tools-sites#typecheck",
        ],
      },
      "verify:sites:play": {
        command: "",
        dependsOn: [
          "@stillwind-internal/apps-play#check:examples",
          "@stillwind-internal/apps-play#fmt:stillwind:check",
          "@stillwind-internal/apps-play#lint:stillwind",
          "@stillwind-internal/apps-play#test",
          "@stillwind-internal/apps-play#typecheck",
          "@stillwind-internal/apps-play#build:acceptance",
          "@stillwind-internal/tools-sites#check:urls:play",
          "@stillwind-internal/tools-sites#prepare:play",
          "@stillwind-internal/tools-site-html#test",
          "@stillwind-internal/tools-site-html#typecheck",
          "@stillwind-internal/tools-sites#test",
          "@stillwind-internal/tools-sites#typecheck",
        ],
      },
      // bench
      "bench:analysis": "vp run @stillwind-internal/benchmarks#bench:analysis",
      "bench:architecture": "vp run @stillwind-internal/benchmarks#bench:architecture",
      "bench:compiler": "vp run @stillwind-internal/benchmarks#bench:compiler",
      "bench:compiler:browser": "vp run @stillwind-internal/benchmarks#bench:compiler:browser",
      "bench:compiler:wasm": "vp run @stillwind-internal/benchmarks#bench:compiler:wasm",
      "bench:host": "vp run @stillwind-internal/benchmarks#bench:host",
      "bench:sorting": "vp run @stillwind-internal/benchmarks#bench:sorting",
      "bench:sorting:wasm": "vp run @stillwind-internal/benchmarks#bench:sorting:wasm",
      "bench:sorting:profile": "vp run @stillwind-internal/benchmarks#bench:sorting:profile",
      "bench:source-map": "vp run @stillwind-internal/benchmarks#bench:source-map",
      // test
      test: {
        command: "",
        dependsOn: ["test:js", "test:rust", "test:fixtures:projects"],
      },
      "test:js": {
        command: "vp test --run",
        cache: testCache,
        dependsOn: [
          "@stillwind/cli#build",
          "@stillwind/host#build",
          "@stillwind/integration#build",
          "@stillwind/native#build",
          "@stillwind/native#collect:local",
          "@stillwind/native#typecheck",
          "@stillwind/projection#build",
          "prettier-plugin-stillwind#build",
          "stillwind#build",
        ],
      },
      "test:rust": {
        command: "cargo test --workspace",
        cache: {
          ...rustCache,
          input: [
            ...rustCache.input,
            {
              pattern: "fixtures/tailwind-v4/utility-order.json",
              base: "workspace",
            },
            { pattern: "packages/core/index.css", base: "workspace" },
            { pattern: "packages/core/css/**", base: "workspace" },
          ],
        },
        dependsOn: [
          "@stillwind-internal/tools-tailwind#generate:tailwind-order",
          "@stillwind-internal/tools-webref#generate:webref",
        ],
      },
      "test:fixtures:projects": {
        command: "",
        dependsOn: ["@stillwind-internal/tools-projects#test:fixtures:projects"],
      },
      "test:tailwind": {
        command: "",
        dependsOn: [
          "@stillwind-internal/tools-tailwind-compat#test:tailwind:numeric-domains",
          "@stillwind-internal/tools-tailwind-compat#test:tailwind:parity",
          "@stillwind-internal/tools-tailwind-compat#test:tailwind:property-order",
        ],
      },
      "test:browser": {
        command: "vp test --run --mode browser",
        cache: false,
        dependsOn: ["@stillwind/native#collect:local", "@stillwind/vscode-extension#build"],
      },
      "test:wasm": {
        command: "vp test --run --mode wasm",
        cache: false,
        dependsOn: ["@stillwind/language-server#build", "@stillwind/native#collect:local"],
      },
      "test:performance": "vp run @stillwind-internal/benchmarks#test:performance",
      "test:performance:full": "vp run @stillwind-internal/benchmarks#test:performance:full",
      "test:e2e": {
        command: "",
        dependsOn: [
          "@stillwind-internal/e2e-harness#test:e2e",
          "@stillwind-internal/e2e-play#test:e2e",
        ],
      },
      "test:e2e:play": "vp run @stillwind-internal/e2e-play#test:e2e",
      "test:e2e:primary": "vp run @stillwind-internal/e2e-harness#test:e2e:primary",
      "test:e2e:compatibility": "vp run @stillwind-internal/e2e-harness#test:e2e:compatibility",
    },
  },
}));
