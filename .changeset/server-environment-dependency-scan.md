---
"@stillwind/integration": patch
---

The Vite integration no longer blocks server-side rendering in a development server when a server environment scans its dependencies, such as the `ssr` environment of a SvelteKit 3 application with `optimizeDeps` discovery enabled. Previously, every server-rendered request timed out after 60 seconds. While the dependency scan of an environment is running, Stillwind now loads the design system without blocking the start of the environment, and the first transform waits for it.
