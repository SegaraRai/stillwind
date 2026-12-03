import { expect, test } from "vite-plus/test";

import { copySourceId } from "./module-ids.ts";

test.each([
  ["/app/routes/a.tsx?tsr-split=component", "/app/routes/a.tsx"],
  ["/app/routes/a.tsx?tsr-shared=1", "/app/routes/a.tsx"],
  ["/app/routes/a.tsx?route-chunk=main", "/app/routes/a.tsx"],
  ["/app/routes/a.tsx?pick=default&pick=$css&lang.tsx", "/app/routes/a.tsx"],
  ["/app/pages/a.vue?macro=true", "/app/pages/a.vue"],
])("a framework copy %s compiles under its file", (id, file) => {
  expect(copySourceId(id)).toBe(file);
});

test.each([
  "/app/pages/a.vue?macro=true&vue&type=script&setup=true&lang.ts",
  "/app/a.tsx?raw",
  "/app/a.tsx?lang.tsx",
  "/app/a.tsx",
  "\0virtual:a?pick=default",
])("an identity %s that may select other text keeps its query", (id) => {
  expect(copySourceId(id)).toBe(id);
});
