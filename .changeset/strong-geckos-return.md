---
"stillwind": patch
"@stillwind/integration": patch
---

Vite builds of the same sources write the same revision to `stillwind-manifest.json` every time. With `emission: "split"`, the client chunks that load CSS contain this revision, so their content and file names also stay the same.
