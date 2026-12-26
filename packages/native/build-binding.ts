import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

const require = createRequire(import.meta.url);
const args = [
  join(dirname(require.resolve("@napi-rs/cli/package.json")), "dist/cli.js"),
  "build",
  "--release",
  "--platform",
  "--esm",
  "--no-const-enum",
  "--manifest-path",
  "../../crates/napi/Cargo.toml",
  "--output-dir",
  ".build/native",
  "--dts",
  "binding.d.ts",
  "--package-json-path",
  "package.json",
];
// Release builds set this variable, because linking against the runner's glibc would raise the
// glibc version that published Linux binaries require. The toolchain only runs on Linux hosts.
if (process.env.NATIVE_USE_NAPI_CROSS === "true") {
  args.push("--use-napi-cross");
}
// A Rust target triple, such as `x86_64-apple-darwin`, selects a target other than the host.
if (process.env.NATIVE_TARGET) {
  args.push("--target", process.env.NATIVE_TARGET);
}

const { status, error } = spawnSync(process.execPath, args, {
  cwd: import.meta.dirname,
  stdio: "inherit",
});
if (error) {
  throw error;
}
if (status === 0) {
  const declarations = join(import.meta.dirname, ".build/native/binding.d.ts");
  writeFileSync(declarations, acceptUndefined(readFileSync(declarations, "utf8")));
}
process.exitCode = status ?? 1;

/**
 * Adds `undefined` to the types of optional object fields and to the results of their callbacks.
 * N-API converts `undefined` and `null` to `None`, but the generated declarations name neither for
 * a field and only `null` for a result. Projects that enable `exactOptionalPropertyTypes` could
 * otherwise not pass an optional value on.
 *
 * @param declarations - Declarations that `napi build` generated, with at most one field per line.
 * A comment or the closing brace of an object type can follow the field on its line.
 * @returns The declarations with the extended field types.
 */
function acceptUndefined(declarations: string): string {
  return declarations.replace(
    /^( +\w+\?: )([^;\n]+?)(?=;| \}|$)/gm,
    (_line, name: string, type: string) =>
      `${name}${type.includes("=>") ? `(${type} | undefined)` : type} | undefined`,
  );
}
