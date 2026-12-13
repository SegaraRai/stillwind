import nimbus, { defineConfig as defineNimbusConfig } from "@cloudflare/nimbus-docs";
import { siteHtml } from "@stillwind-internal/tools-site-html/astro";
import { stillwind } from "@stillwind/integration/astro";
import { defineConfig } from "astro/config";

import { referenceMarkdown } from "./src/components/docs/reference/markdown";
import { packageManagerPlugin } from "./src/lib/docs/package-managers";

const { componentMap, sourcePlugin } = await referenceMarkdown();

export default defineConfig({
  trailingSlash: "never",
  compressHTML: "jsx",
  integrations: [
    nimbus(
      defineNimbusConfig({
        site: process.env.PUBLIC_WEBSITE_URL ?? "https://stillwind.dev",
        title: "Stillwind",
        description: "Compile component styles, enforce your design system, and ship static CSS.",
        locale: "en",
        github: "https://github.com/SegaraRai/stillwind",
        editPattern: "https://github.com/SegaraRai/stillwind/edit/main/apps/website/{path}",
        socialImage: "/og.png",
        sidebar: {
          items: [
            "docs", // Getting Started
            {
              label: "Introduction",
              items: [
                "docs/why",
                "docs/guides/migrating-from-tailwind",
                "docs/guides/tailwind-compatibility",
                "docs/guides/migrating-from-css",
                "docs/agents",
              ],
            },
            {
              label: "Writing styles",
              items: [
                "docs/guides/style",
                "docs/guides/reusable-styles",
                "docs/guides/responsive-styles",
                "docs/guides/runtime-conditions",
                "docs/guides/animations",
                "docs/guides/view-transitions",
                "docs/guides/recommended-practices",
              ],
            },
            {
              label: "Keeping styles in order",
              items: [
                "docs/guides/design-systems",
                "docs/guides/element-relationships",
                "docs/guides/lint-adoption",
              ],
            },
            {
              label: "Concepts",
              items: [
                "docs/concepts/how-styles-compile",
                "docs/concepts/stylesheets",
                "docs/concepts/css-ordering",
              ],
            },
            {
              label: "Integrations",
              items: [
                "docs/integrations",
                "docs/guides/web-components",
                "docs/editors",
                "docs/formatters",
              ],
            },
            {
              label: "Plugins",
              autogenerate: {
                directory: "docs/plugins",
              },
            },
            {
              label: "Reference",
              items: [
                "docs/utilities-and-variants",
                "docs/configuration",
                "docs/cli",
                {
                  label: "Macros",
                  items: [
                    "docs/macros",
                    "docs/macros/style",
                    "docs/macros/anchor-scope",
                    "docs/macros/css",
                    "docs/macros/forward",
                    "docs/macros/keyframes",
                    "docs/macros/media",
                    "docs/macros/recipe",
                    "docs/macros/view-transition",
                    "docs/macros/when",
                    "docs/macros/ref",
                    "docs/macros/ref/condition",
                    "docs/macros/ref/in",
                    "docs/macros/ref/at",
                    "docs/macros/ref/as-container",
                    "docs/macros/ref/as-anchor",
                    "docs/macros/ref/position-anchor",
                  ],
                },
                {
                  label: "At-rules",
                  autogenerate: {
                    directory: "docs/at-rules",
                  },
                },
                {
                  label: "Lint rules",
                  autogenerate: {
                    directory: "docs/lints",
                  },
                },
                {
                  label: "Compiler errors",
                  autogenerate: {
                    directory: "docs/errors",
                  },
                },
              ],
            },
          ],
        },
      }),
      {
        markdown: {
          componentMap,
          mdastPlugins: [sourcePlugin, packageManagerPlugin],
        },
        rules: {
          "nimbus/frontmatter-shape": "error",
          "nimbus/internal-link": "error",
        },
      },
    ),
    stillwind(),
    siteHtml({
      cloudflareWebAnalytics: true,
      contentSecurityPolicy: {
        "default-src": ["'self'"],
        // Pagefind and the candidate lookup compile WASM.
        "script-src": ["'self'", "'wasm-unsafe-eval'"],
        "style-src": ["'self'"],
        // Pages set custom properties in style attributes.
        "style-src-attr": ["'unsafe-inline'"],
        // Icon utilities embed SVG images as data URLs.
        "img-src": ["'self'", "data:"],
        "object-src": ["'none'"],
        "base-uri": ["'none'"],
        "form-action": ["'self'"],
        "frame-ancestors": ["'none'"],
      },
    }),
  ],
  vite: {
    ssr: {
      external: ["@stillwind/host", "@stillwind/native"],
    },
    build: {
      rolldownOptions: {
        external: ["@stillwind/host", "@stillwind/native"],
      },
    },
    worker: {
      format: "es",
    },
  },
  server: {
    port: 4322,
    // The candidate lookup runs the threaded WASM compiler, which needs a cross-origin isolated
    // page. Deployments set these headers for that page only in public/_headers.
    headers: {
      "Cross-Origin-Opener-Policy": "same-origin",
      "Cross-Origin-Embedder-Policy": "require-corp",
    },
  },
  build: {
    inlineStylesheets: "never",
  },
});
