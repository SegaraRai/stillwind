import { existsSync } from "node:fs";
import path from "node:path";
import process from "node:process";

import type { TypeFactsEnvironment } from "../tsrs/project.ts";

/**
 * Normalizes filesystem names used as keys in the virtual checker overlay.
 *
 * @param fileName - Absolute or relative filesystem path.
 * @returns An absolute path with forward slashes, lowercased on Windows to match case-insensitive
 * filesystem lookups.
 */
export const normalize = (fileName: string) => {
  const name = path.resolve(fileName).replaceAll("\\", "/");
  return process.platform === "win32" ? name.toLowerCase() : name;
};

/**
 * Selects the TypeScript environment before starting a checker.
 *
 * @param root - Filesystem project directory, resolved to an absolute path.
 * @param tsconfig - Absolute or root-relative config path. Omission selects an existing root
 * `tsconfig.json`. False selects isolated defaults even when that file exists.
 * @returns Fixed settings without evaluating configuration or starting the checker.
 * @throws If an explicitly selected path is empty or its configuration file does not exist.
 */
export function resolveTypeFactsEnvironment(
  root: string,
  tsconfig?: string | false,
): TypeFactsEnvironment {
  root = path.resolve(root);
  if (typeof tsconfig === "string" && !tsconfig.trim()) {
    throw new Error("TypeScript configuration path must not be empty");
  }
  const configPath = path.resolve(root, typeof tsconfig === "string" ? tsconfig : "tsconfig.json");
  if (typeof tsconfig === "string" && !existsSync(configPath)) {
    throw new Error(`TypeScript configuration does not exist: ${configPath}`);
  }
  return {
    root,
    project:
      tsconfig !== false && existsSync(configPath)
        ? {
            kind: "configured",
            configPath,
          }
        : {
            kind: "isolated",
          },
  };
}
