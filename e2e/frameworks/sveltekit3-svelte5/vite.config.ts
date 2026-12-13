import { fixtureTasks } from "@stillwind-internal/e2e-harness/config";
import { defineConfig, lazyPlugins } from "vite-plus";

export default defineConfig({
  run: {
    tasks: fixtureTasks("vite", import.meta.dirname),
  },
  // Vite disables the dependency scan of server environments by default. Applications with
  // CommonJS dependencies enable it, and then the scan starts before the `buildStart` hook of
  // the `ssr` environment.
  environments: {
    ssr: {
      optimizeDeps: {
        noDiscovery: false,
      },
    },
  },
  plugins: lazyPlugins(async () => {
    const { stillwind } = await import("@stillwind/integration/vite");
    const { sveltekit } = await import("@sveltejs/kit/vite");
    const { default: adapter } = await import("@sveltejs/adapter-node");
    return [
      stillwind({
        emission: process.env.STILLWIND_E2E_PROFILE === "split" ? "split" : "single",
      }),
      sveltekit({
        adapter: adapter(),
      }),
    ];
  }),
});
