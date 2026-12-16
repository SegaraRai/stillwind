---
"@stillwind/cli": patch
"stillwind": patch
---

Analysis and builds now compile the modules of one batch on several threads when no custom name generator is configured, and compute the canonical spellings that `prefer-canonical-utilities` checks ahead of time. Compiling the 264 modules of a SvelteKit project took about 1.6 seconds and now takes about 0.7 seconds. The output stays the same.
