import { expect, test } from "vite-plus/test";

import { resolveResources } from "./resources.ts";

test("replaces both resource token kinds literally and leaves unknown tokens intact", () => {
  const css = `__stillwind_resource_${"a".repeat(64)}__`;
  const js = `__stillwind_js_resource_${"b".repeat(64)}__`;
  const unknown = `__stillwind_resource_${"0".repeat(64)}__`;
  const references = new Map([
    [css, "/a$&.woff2"],
    [js, "/b.svg"],
  ]);
  expect(resolveResources(`${css} ${js} ${css} ${unknown}`, references)).toBe(
    `/a$&.woff2 /b.svg /a$&.woff2 ${unknown}`,
  );
});
