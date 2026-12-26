// Executes independently rendered folded and reference expressions in fresh environments.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const cases = JSON.parse(readFileSync(0, "utf8"));
// Generated calls use the same export names in both runtimes.
const runtimes = [
  await import("../../../packages/core/src/runtime/development.ts"),
  await import("../../../packages/core/src/runtime/index.ts"),
];
let count = 0;
for (const runtime of runtimes) {
  for (const item of cases) {
    for (const truth of [false, true]) {
      const valueKinds = ["number", "boolean", "text", "url", "coercion", "getter"];
      // Only optional custom properties accept a value that omits them.
      for (const valueKind of item.optional ? [...valueKinds, "missing"] : valueKinds) {
        const execute = (code) => {
          const state = { current: 0 };
          const value = (index) => {
            switch (valueKind) {
              case "number":
                return index;
              case "missing":
                return (index % 2 === 0) === truth ? undefined : index;
              case "boolean":
                return index % 2 === 0;
              case "text":
                return '` ${text} " \\ \n ; :';
              case "url":
                return new URL(`https://example.test/${index}`);
              case "getter":
                return {
                  get active() {
                    return truth;
                  },
                };
              case "coercion":
                return {
                  toString() {
                    return String(index);
                  },
                };
            }
          };
          const test = () => {
            return truth;
          };
          const base = () => {
            if (truth) {
              return new Proxy(
                { style: { "--old": "old" }, "data-base": 1 },
                {
                  ownKeys(target) {
                    return Reflect.ownKeys(target);
                  },
                  get(target, key) {
                    return target[key];
                  },
                },
              );
            }
            return null;
          };
          const payload = () => {
            return truth ? { "--x": "old" } : null;
          };
          try {
            // eslint-disable-next-line typescript/no-implied-eval -- This test executes compiler-generated expressions against the runtime helpers.
            const result = new Function(
              ...Object.keys(runtime),
              "value",
              "test",
              "base",
              "payload",
              "state",
              `return (${code});`,
            )(...Object.values(runtime), value, test, base, payload, state);
            // Direct props may retain empty class and undefined style fields.
            const classProperty = item.format === "class-name-object" ? "className" : "class";
            if (result[classProperty] === "" || result[classProperty] === undefined) {
              delete result[classProperty];
            }
            if (result.style === undefined) {
              delete result.style;
            }
            return {
              result: JSON.parse(
                JSON.stringify(result, (_key, entry) =>
                  typeof entry === "function" ? "[function]" : entry,
                ),
              ),
              keys: Object.keys(result),
              styleKeys:
                result.style && typeof result.style === "object" ? Object.keys(result.style) : null,
            };
          } catch (error) {
            return { error: [error.constructor.name, error.message] };
          }
        };
        assert.deepEqual(
          execute(item.optimized),
          execute(item.reference),
          JSON.stringify({
            ...item,
            development: runtime === runtimes[0],
            truth,
            valueKind,
          }),
        );
        count++;
      }
    }
  }
}
console.log(`${count} generated-JS differential executions passed`);
