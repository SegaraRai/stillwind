import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";

import { expect, test } from "vite-plus/test";

interface Message {
  id?: number;
  method?: string;
  params?: unknown;
  result?: unknown;
  error?: { message: string };
}

/** Starts the TypeScript 7 language server over stdio in this package directory. */
function startLanguageServer() {
  const manifest = createRequire(import.meta.url).resolve("typescript/package.json");
  const tsc = path.join(path.dirname(manifest), "bin/tsc");
  const server = spawn(process.execPath, [tsc, "--lsp", "--stdio"], {
    cwd: path.join(import.meta.dirname, "../.."),
    stdio: ["pipe", "pipe", "ignore"],
  });
  const pending = new Map<
    number,
    { resolve: (value: unknown) => void; reject: (error: Error) => void }
  >();
  let nextId = 1;
  let buffer = Buffer.alloc(0);

  function send(message: Message) {
    const body = Buffer.from(JSON.stringify({ jsonrpc: "2.0", ...message }), "utf8");
    server.stdin.write(`Content-Length: ${body.length}\r\n\r\n`);
    server.stdin.write(body);
  }

  function receive(message: Message) {
    if (message.method !== undefined && message.id !== undefined) {
      // Server requests such as workspace/configuration expect a response before they continue.
      const items = (message.params as { items?: unknown[] } | undefined)?.items;
      send({ id: message.id, result: items ? items.map(() => null) : null });
      return;
    }
    if (message.id === undefined || message.method !== undefined) {
      return;
    }
    const request = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) {
      request?.reject(new Error(message.error.message));
    } else {
      request?.resolve(message.result);
    }
  }

  server.on("exit", (code) => {
    for (const request of pending.values()) {
      request.reject(new Error(`The TypeScript language server exited with code ${code}`));
    }
    pending.clear();
  });
  server.stdout.on("data", (chunk: Buffer) => {
    buffer = Buffer.concat([buffer, chunk]);
    for (;;) {
      const headerEnd = buffer.indexOf("\r\n\r\n");
      if (headerEnd < 0) {
        return;
      }
      const length = Number(
        /Content-Length: (\d+)/i.exec(buffer.subarray(0, headerEnd).toString())?.[1],
      );
      const bodyStart = headerEnd + 4;
      if (buffer.length < bodyStart + length) {
        return;
      }
      const body = buffer.subarray(bodyStart, bodyStart + length).toString("utf8");
      buffer = buffer.subarray(bodyStart + length);
      receive(JSON.parse(body) as Message);
    }
  });

  return {
    request(method: string, params?: unknown): Promise<unknown> {
      const id = nextId++;
      send({ id, method, params });
      return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
    },
    notify(method: string, params?: unknown) {
      send({ method, params });
    },
    async close() {
      await this.request("shutdown");
      this.notify("exit");
      server.stdin.end();
    },
  };
}

/** Converts a UTF-16 offset in `code` to an LSP position. */
function position(code: string, offset: number) {
  const lines = code.slice(0, offset).split("\n");
  return { line: lines.length - 1, character: lines.at(-1)!.length };
}

async function checkCompletions(
  code: string,
  check: (completions: (text: string, after?: string) => Promise<string[]>) => Promise<void>,
) {
  const fileName = path.join(import.meta.dirname, "completion.fixture.ts");
  const uri = pathToFileURL(fileName).href;
  const server = startLanguageServer();
  try {
    await server.request("initialize", {
      processId: process.pid,
      rootUri: pathToFileURL(path.join(import.meta.dirname, "../..")).href,
      capabilities: { textDocument: { diagnostic: {}, completion: {} } },
    });
    server.notify("initialized", {});
    server.notify("textDocument/didOpen", {
      textDocument: { uri, languageId: "typescript", version: 1, text: code },
    });
    const diagnostics = (await server.request("textDocument/diagnostic", {
      textDocument: { uri },
    })) as { items: { message: string }[] };
    expect(diagnostics.items.map((item) => item.message)).toEqual([]);
    await check(async (text, after) => {
      const context = after === undefined ? undefined : code.indexOf(after);
      if (context !== undefined) {
        expect(context).toBeGreaterThanOrEqual(0);
      }
      const start =
        context === undefined
          ? code.lastIndexOf(JSON.stringify(text))
          : code.indexOf(JSON.stringify(text), context);
      expect(start).toBeGreaterThanOrEqual(0);
      const result = (await server.request("textDocument/completion", {
        textDocument: { uri },
        position: position(code, start + 2),
      })) as { items: { label: string }[] } | { label: string }[] | null;
      const items = Array.isArray(result) ? result : (result?.items ?? []);
      return items.map((item) => item.label);
    });
  } finally {
    await server.close();
  }
}

test("style inputs do not suggest their inferred literals and retain ref template inputs", async () => {
  await checkCompletions(
    `import { style } from "stillwind/react";
declare const active: boolean;
const ref = style.ref();
style("flex gap-2");
style({ "hover:": "underline", "focus:": ["text-red-500"] });
style(["px-2 py-1", { "active:": "opacity-50" }]);
style(active ? "block" : "hidden");
style({ class: ["external-class", active && "external-active"], "--tone": active ? "red" : "blue" });
style(
  \`\${ref()}:flex\`,
  { "hover:": \`\${ref.in(ref)}:grid\` },
  [\`\${ref.at("width >= 40rem")}:block\`],
);
`,
    async (completions) => {
      for (const text of [
        "flex gap-2",
        "underline",
        "text-red-500",
        "px-2 py-1",
        "opacity-50",
        "block",
        "hidden",
        "external-class",
        "external-active",
        "red",
        "blue",
      ]) {
        expect(await completions(text)).toEqual([]);
      }
    },
  );
}, 30_000);

test("literal recipe values omit self-completions while selections, defaults, and compounds retain choices", async () => {
  await checkCompletions(
    `import { style } from "stillwind/react";
declare const active: boolean;
const button = style.recipe("rounded", {
  variants: {
    size: { sm: "text-sm", lg: ["text-lg", { "hover:": "font-bold" }] },
    disabled: { false: null, true: "opacity-50" },
    count: { 0: "p-0", 1: "p-1" },
    tone: { warm: { "--tone": active ? "red" : "pink" }, cool: null },
  },
  defaultVariants: { size: "sm", disabled: false, count: 0 },
  compoundVariants: [
    { size: "sm", disabled: true, class: { "hover:": "shadow-md" } },
    { size: ["lg"], count: [0, 1], className: "underline" },
  ],
});
button({ size: "lg", disabled: true, count: 1 });
type LimitedVariants = { size: { sm: "text-xs" | "text-base" } };
style.recipe<LimitedVariants>(null, { variants: { size: { sm: "text-xs" } } });
`,
    async (completions) => {
      for (const text of [
        "text-sm",
        "text-lg",
        "font-bold",
        "opacity-50",
        "p-0",
        "p-1",
        "shadow-md",
        "underline",
        "red",
        "pink",
      ]) {
        expect(await completions(text), text).toEqual([]);
      }
      for (const [text, after] of [
        ["lg", "button("],
        ["sm", "defaultVariants:"],
        ["sm", "compoundVariants:"],
        ["lg", "compoundVariants:"],
      ] as const) {
        expect((await completions(text, after)).toSorted(), after).toEqual(["lg", "sm"]);
      }
      expect((await completions("text-xs")).toSorted()).toEqual(["text-base", "text-xs"]);
    },
  );
}, 30_000);

test("finite macro choices remain available as string completions", async () => {
  await checkCompletions(
    `import { style } from "stillwind/react";
const ref = style.ref();
style(style.anchorScope("all"), ref.asContainer("size"));
const button = style.recipe("flex", {
  variants: { size: { sm: "text-sm", lg: "text-lg" } },
  defaultVariants: { size: "sm" },
});
button({ size: "lg" });
style<readonly [{ class: "external-a" | "external-b" }]>({ class: "external-a" });
style<readonly [{ "--theme": "theme-a" | "theme-b" }]>({ "--theme": "theme-a" });
`,
    async (completions) => {
      expect(await completions("all")).toEqual(expect.arrayContaining(["all", "none"]));
      expect(await completions("size")).toEqual(expect.arrayContaining(["size", "inline-size"]));
      expect(await completions("sm")).toEqual(expect.arrayContaining(["sm", "lg"]));
      expect(await completions("lg")).toEqual(expect.arrayContaining(["sm", "lg"]));
      expect(await completions("external-a")).toEqual(["external-a", "external-b"]);
      expect(await completions("theme-a")).toEqual(["theme-a", "theme-b"]);
    },
  );
}, 30_000);
