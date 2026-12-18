import childProcess from "node:child_process";
import { createRequire, syncBuiltinESMExports } from "node:module";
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

let pending = 0;
let restore: (() => void) | undefined;

/**
 * Runs an asynchronous action while `child_process.spawn` hides the console windows of new
 * processes.
 *
 * TypeScript 7 converters start their `tsc --api` process with `spawn` on their first parse,
 * possibly after an `await`, and have no option for `windowsHide`. Under Electron, `Code.exe` is a
 * Windows GUI program without a console, so Windows opens a visible console for the process unless
 * the spawn call hides it. Overlapping actions share one replacement, which stays installed until
 * the last action settles. Other processes that start in that time also hide their consoles.
 *
 * @param action - Function that may start processes synchronously or before its promise settles.
 * @returns The action's result. The original `spawn` is restored after the last pending action
 * settles.
 * @throws If the action throws or its promise rejects.
 */
export async function withHiddenSpawnWindows<T>(action: () => T | Promise<T>): Promise<T> {
  if (pending++ === 0) {
    const { spawn } = childProcess;
    childProcess.spawn = ((command: string, args: readonly string[], options: object) =>
      spawn(command, args, {
        ...options,
        windowsHide: true,
      })) as typeof spawn;
    // ESM imports of `node:child_process` read a copy that only this call updates.
    syncBuiltinESMExports();
    restore = () => {
      childProcess.spawn = spawn;
      syncBuiltinESMExports();
    };
  }
  try {
    return await action();
  } finally {
    if (--pending === 0) {
      restore?.();
      restore = undefined;
    }
  }
}
