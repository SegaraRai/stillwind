// Declares the module that exports the stylesheet manifest of a production Vite build. Reference
// this file from server code with `/// <reference types="@stillwind/integration/manifest" />`.
declare module "virtual:stillwind/manifest" {
  import type { StylesheetManifest } from "stillwind/css";

  /**
   * Manifest of the stylesheets that the client environment emitted for the whole application,
   * which `stylesheetLinks` and `loadStyles` from `stillwind/css` read. It is `undefined` in
   * development, in builds without document styles, and in server output whose process did not
   * build the client environment.
   */
  const manifest: StylesheetManifest | undefined;
  export default manifest;
}
