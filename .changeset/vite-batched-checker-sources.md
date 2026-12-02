---
"@stillwind/integration": patch
---

Vite builds with many query-suffixed modules are faster. Modules such as the route chunks that TanStack Router creates with `?tsr-split=` no longer make the TypeScript checker rebuild its program once for each module. Producers that wait for compilation in the same environment now enter the checker together. In a build of tanstack.com, the checker rebuilt its program 9 times instead of 217 times, and the build took 127 seconds instead of 714 seconds.
