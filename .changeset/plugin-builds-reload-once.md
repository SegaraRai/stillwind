---
"stillwind": patch
"@stillwind/cli": patch
"@stillwind/integration": patch
---

Builds, development servers, and `stillwind check` are faster in projects with many connected modules:

- A build defines the plugin utilities of all source files together, such as the icons of `@stillwind/plugin-iconify`. Before, it compiled all earlier modules again for each module that used a new icon. When a plugin rejects a utility, the build fails only if it compiles a module that uses the utility.
- Compilations of modules with the same dependencies share the search through these dependencies.
- Changes to the theme and new plugin utilities compile the affected modules in parallel.

In a SvelteKit application with about 470 source files, the production build took 20 seconds instead of 142 seconds.
