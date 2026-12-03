/// <reference types="../manifest.d.ts" />

import { stylesheetLinks } from "stillwind/css";
import manifest from "virtual:stillwind/manifest";

if (manifest) {
  stylesheetLinks(manifest, ["src/routes/index.tsx"]);
}

// @ts-expect-error The manifest is absent in development and in builds without document styles.
stylesheetLinks(manifest, []);
