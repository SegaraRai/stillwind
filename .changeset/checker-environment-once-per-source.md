---
"@stillwind/cli": patch
"@stillwind/integration": patch
"@stillwind/language-server": patch
---

Type-aware analysis of Svelte and Astro components no longer slows down as a project grows. Before this change, Stillwind prepared the checker inputs of every component again each time it followed an import, and it resolved the Svelte declaration files again for each component. In one SvelteKit project with 157 files, `stillwind check` went from about 64 seconds to about 14 seconds.
