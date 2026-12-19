import { createRequire } from "node:module";
import path from "node:path";

const require = createRequire(import.meta.url);

/**
 * Directory of the TypeScript 7 package that converters use to parse scripts.
 *
 * Converters that need TypeScript 7 start a `tsc --api` process of this package. It is tsrs, the
 * same TypeScript 7 port that the host's checker uses, so applications need no TypeScript 7
 * installation of their own.
 */
export const typescriptDirectory = path.dirname(require.resolve("tsrs/package.json"));
