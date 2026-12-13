---
"@stillwind/cli": patch
"@stillwind/language-server": patch
---

`stillwind check`, `stillwind fmt`, and the language server analyze component files such as Svelte, Vue, and Astro files much faster. Before this change, the time to map source positions grew with the square of the file's projection size. In one SvelteKit project with 155 files, `stillwind check` went from about 80 seconds to about 13 seconds.
