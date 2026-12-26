---
"@stillwind/analysis": patch
"prettier-plugin-stillwind": patch
---

`SourceFormatter` and the Prettier plugin format consecutive files faster. They keep the analyzed project and read only the files that changed on disk. They load the configuration again when the configuration file or a file that it imports changes. An added project that matches a glob in `projects` takes effect in a new process. In a large SvelteKit application, each file after the first takes about 0.5 seconds instead of 3 seconds.
