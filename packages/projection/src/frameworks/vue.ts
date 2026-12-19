import path from "node:path";

import { NodeTypes, type RootNode, type TemplateChildNode } from "@vue/compiler-dom";
import { parse } from "@vue/compiler-sfc";
import {
  createIRPipeline,
  createVueSource,
  getDefaultCompilerOptions,
  type SourceSnapshot,
  type SpanMapping,
} from "@vue/content-mapper";
// The package has no export map. These modules hold the code generation of its content mapper,
// whose public entry resolves TypeScript 7 only from the project directory.
import { useServiceScript } from "@vue/content-mapper/lib/codegen/index.js";
import { toTransformResult } from "@vue/content-mapper/lib/result/transformResult.js";
import { loadTypeScript } from "@vue/content-mapper/typescript.js";

import { originalRange, PreparationError, type ScriptRegion } from "../preparation.ts";
import type { SourceProjection } from "../protocol.ts";
import { converterIdentity, sourceRegions } from "./common.ts";
import { typescriptDirectory } from "./typescript.ts";

/** Vue compiler options, TypeScript facade, IR pipeline, and converter identity shared by all conversions. */
let runtime:
  | {
      options: ReturnType<typeof getDefaultCompilerOptions>;
      ts: ReturnType<typeof loadTypeScript>;
      pipeline: ReturnType<typeof createIRPipeline>;
      converter: SourceProjection["converter"];
    }
  | undefined;

/**
 * Converts a Vue component to a service script and records original scopes and attribute quotes.
 *
 * @param source - Complete original Vue single-file component text.
 * @param filename - Component filename used by the parser and the Vue code generator. Its generated
 * script references the global template helper declarations of `@vue/content-mapper` by path.
 * @returns Generated TypeScript or TSX with the converter's span mappings. The setup realm inherits
 * ordinary script imports when both scripts exist. Template edits use the setup realm, or the
 * ordinary script realm when only that script exists.
 * @throws {PreparationError} If component parsing fails, the generated script reports a converter
 * failure, or original script ranges are invalid.
 * @throws If converter metadata cannot be loaded, TypeScript 7 cannot start, or code generation
 * otherwise fails.
 */
export async function convert(source: string, filename: string): Promise<SourceProjection> {
  runtime ??= (() => {
    const options = getDefaultCompilerOptions();
    const ts = loadTypeScript(path.join(typescriptDirectory, "package.json"));
    const converter = converterIdentity("@vue/content-mapper", {
      options,
      typescript: converterIdentity("tsrs", {}).version,
    });
    return {
      options,
      ts,
      pipeline: createIRPipeline(ts, options),
      converter,
    };
  })();
  const { ts, options, pipeline, converter } = runtime;

  const parsed = parse(source, {
    filename,
  });
  if (parsed.errors.length) {
    const error = parsed.errors[0];
    throw new PreparationError(
      {
        kind: "syntax",
        detail: String(error),
      },
      converter,
      typeof error === "object" && "loc" in error
        ? originalRange(source, error.loc?.start.offset, error.loc?.end.offset)
        : undefined,
    );
  }

  const snapshot: SourceSnapshot = {
    getText: (start, end) => source.slice(start, end),
    getLength: () => source.length,
    getChangeRange: () => undefined,
  };
  const component = createVueSource(ts, options, pipeline, filename, snapshot);
  const serviceScript = useServiceScript(ts, component, [])();
  const result = toTransformResult(serviceScript, component.ir, component.ir.content, true);
  if (result.diagnostics?.length) {
    const diagnostic = result.diagnostics[0]!;
    throw new PreparationError(
      {
        kind: "projection",
        detail: diagnostic.messageText,
      },
      converter,
      originalRange(source, diagnostic.start, diagnostic.start + diagnostic.length),
    );
  }

  const { code, verbatim } = compactProjection(source, result.text, result.mappings);

  const scripts: ScriptRegion[] = [];
  const { script, scriptSetup } = parsed.descriptor;
  if (script) {
    scripts.push({
      id: 0,
      start: script.loc.start.offset,
      end: script.loc.end.offset,
    });
  }
  if (scriptSetup) {
    scripts.push({
      id: 1,
      start: scriptSetup.loc.start.offset,
      end: scriptSetup.loc.end.offset,
      ...(script ? { parent: 0 } : {}),
    });
  }

  return {
    syntax: {
      language: scriptLanguage(result.extension, converter),
      moduleKind: "module",
    },
    code,
    map: {
      kind: "volar",
      mappings: [
        {
          sourceOffsets: verbatim.map((mapping) => mapping[2]),
          generatedOffsets: verbatim.map((mapping) => mapping[0]),
          lengths: verbatim.map((mapping) => mapping[3]),
        },
      ],
    },
    converter,
    importRealms: scripts,
    editableRegions: quotedRegions(
      source,
      parsed.descriptor.template?.ast,
      sourceRegions(source, scripts, scriptSetup ? 1 : script ? 0 : undefined, converter),
    ),
  };
}

/**
 * Selects the parser syntax of a generated script from its virtual extension.
 *
 * @param extension - Extension that the code generator chose for the script.
 * @param converter - Converter identity attached to a failure.
 * @returns The script language of the extension.
 * @throws {PreparationError} If the extension does not name a JavaScript or TypeScript script.
 */
function scriptLanguage(
  extension: string,
  converter: SourceProjection["converter"],
): SourceProjection["syntax"]["language"] {
  switch (extension) {
    case ".js":
      return "js";
    case ".jsx":
      return "jsx";
    case ".ts":
      return "ts";
    case ".tsx":
      return "tsx";
  }
  throw new PreparationError(
    {
      kind: "projection",
      detail: `Vue converter produced an unsupported ${extension} script`,
    },
    converter,
  );
}

/**
 * Removes padding whitespace from a generated script and keeps the mappings of copied text.
 *
 * Atom mappings also cover generated wrapper text, such as the call around a template binding.
 * The compiler proves wrappers by their missing correspondence, so only mappings whose generated
 * text equals their original text describe the projection, whatever their kind. The code generator also pads template expressions with spaces that
 * an atom maps to the whole expression, as in `( style ( base ))` for `style(base)` or
 * `new  (Factory) ()` for `new Factory()`. The compiler compares retained expressions with the
 * original text, so a space in an atom of only spaces and brackets is removed unless both of its
 * neighbors are word characters or both are operator characters, which keeps the tokens of the
 * script unchanged.
 *
 * @param source - Original component text.
 * @param text - Generated script.
 * @param mappings - Span mappings of `text` in UTF-16 code units.
 * @returns The script without padding, and its verbatim mappings with generated offsets of the
 * returned script. Removed spaces are never inside a mapping of copied text.
 */
function compactProjection(source: string, text: string, mappings: readonly SpanMapping[]) {
  const word = /[\p{ID_Continue}$\u200c\u200d]/u;
  const operator = /[-+*/%<>=!&|^~?:.]/;

  const charAt = (value: string, offset: number): string => {
    if (offset < 0 || offset >= value.length) {
      return "";
    }
    const codePoint = value.codePointAt(offset);
    return codePoint === undefined ? "" : String.fromCodePoint(codePoint);
  };
  const charBefore = (value: string, offset: number): string => {
    if (offset <= 0 || offset > value.length) {
      return "";
    }
    const code = value.charCodeAt(offset - 1);
    if (code >= 0xdc00 && code <= 0xdfff && offset >= 2) {
      const high = value.charCodeAt(offset - 2);
      if (high >= 0xd800 && high <= 0xdbff) {
        return value.slice(offset - 2, offset);
      }
    }
    return value[offset - 1]!;
  };

  const verbatim: SpanMapping[] = [];
  for (const mapping of mappings) {
    const [start, length, originalStart, originalLength, kind, features] = mapping;
    const generated = text.slice(start, start + length);
    const original = source.slice(originalStart, originalStart + originalLength);
    if (generated === original) {
      verbatim.push(mapping);
      continue;
    }
    // An atom can cover authored text together with inserted text, as in `active.value` for
    // the template binding `active`. The authored text is copied when it occurs once in the
    // atom with word boundaries on both sides, or as the receiver of `${original}.value`.
    if (
      !original ||
      !word.test(charAt(original, 0)) ||
      !word.test(charBefore(original, original.length))
    ) {
      continue;
    }
    let matched: number | undefined;
    if (generated === `${original}.value`) {
      matched = 0;
    } else {
      const offsets: number[] = [];
      for (let index = generated.indexOf(original); index >= 0;) {
        if (
          !word.test(charBefore(generated, index)) &&
          !word.test(charAt(generated, index + original.length))
        ) {
          offsets.push(index);
        }
        index = generated.indexOf(original, index + 1);
      }
      if (offsets.length === 1) {
        matched = offsets[0]!;
      }
    }
    if (matched !== undefined) {
      verbatim.push([
        start + matched,
        originalLength,
        originalStart,
        originalLength,
        kind,
        features,
      ]);
    }
  }
  const copied = new Uint8Array(text.length + 1);
  for (const [start, length] of verbatim) {
    copied.fill(1, start, start + length);
  }
  const removed = new Uint8Array(text.length + 1);
  for (const [start, length] of mappings) {
    if (length === 0) {
      continue;
    }
    const end = start + length;
    if (!/^[ ()[\]{},]+$/.test(text.slice(start, end))) {
      continue;
    }
    for (let offset = start; offset < end; offset++) {
      if (text[offset] !== " " || copied[offset]) {
        continue;
      }
      // Look past already-removed spaces on the left so runs of 2+ spaces between two words
      // or two operators keep one separating space instead of merging adjacent tokens.
      let left = offset;
      while (left > 0 && removed[left - 1]) {
        left--;
      }
      const before = charBefore(text, left);
      const after = charAt(text, offset + 1);
      if (
        !(word.test(before) && word.test(after)) &&
        !(operator.test(before) && operator.test(after))
      ) {
        removed[offset] = 1;
      }
    }
  }
  // `shift[offset]` counts the removed code units before `offset`.
  const shift = new Uint32Array(text.length + 1);
  const chunks: string[] = [];
  let runStart = 0;
  for (let offset = 0; offset < text.length; offset++) {
    const drop = removed[offset]!;
    shift[offset + 1] = shift[offset]! + drop;
    if (drop) {
      if (runStart < offset) {
        chunks.push(text.slice(runStart, offset));
      }
      runStart = offset + 1;
    }
  }
  let code: string;
  if (chunks.length === 0 && runStart === 0) {
    code = text;
  } else {
    if (runStart < text.length) {
      chunks.push(text.slice(runStart));
    }
    code = chunks.join("");
  }
  return {
    code,
    verbatim: verbatim.map(
      ([start, length, originalStart, originalLength, kind, features]): SpanMapping => [
        start - shift[start]!,
        length,
        originalStart,
        originalLength,
        kind,
        features,
      ],
    ),
  };
}

/**
 * Splits editable ranges around Vue directive expressions to retain their surrounding quotes.
 *
 * @param source - Original component text used to inspect the characters around each expression.
 * @param root - Parsed template AST, or undefined when no template is available.
 * @param regions - Sorted editable ranges to update in place. Expressions must be fully contained
 * in one range to receive quote context.
 * @returns The same array with contained, quoted directive expressions split into separate ranges.
 * If the template is absent, the array is unchanged.
 */
function quotedRegions(
  source: string,
  root: RootNode | undefined,
  regions: SourceProjection["editableRegions"],
) {
  if (!root) {
    return regions;
  }

  const quotes: {
    /** Inclusive original UTF-16 offset of the directive expression, excluding its quote. */
    start: number;
    /** Exclusive original UTF-16 offset, before the closing quote. */
    end: number;
    /** HTML quote surrounding the expression, retained when compiler edits are inserted. */
    attributeQuote: "single" | "double";
  }[] = [];

  /**
   * Records directive expressions whose original text has matching surrounding quotes.
   *
   * @param node - Template subtree parsed from `source`. Root and element children are traversed,
   * and matching expression ranges are appended to `quotes` without changing the AST.
   */
  function visit(node: RootNode | TemplateChildNode) {
    if (node.type === NodeTypes.ELEMENT) {
      for (const prop of node.props) {
        if (prop.type !== NodeTypes.DIRECTIVE || !prop.exp) {
          continue;
        }
        const start = prop.exp.loc.start.offset;
        const end = prop.exp.loc.end.offset;
        const quote = source[start - 1];
        if ((quote === '"' || quote === "'") && source[end] === quote) {
          quotes.push({
            start,
            end,
            attributeQuote: quote === '"' ? "double" : "single",
          });
        }
      }
    }
    if (node.type === NodeTypes.ROOT || node.type === NodeTypes.ELEMENT) {
      for (const child of node.children) {
        visit(child);
      }
    }
  }
  visit(root);

  for (const quote of quotes) {
    const index = regions.findIndex(
      (region) => region.start <= quote.start && quote.end <= region.end,
    );
    if (index < 0) {
      continue;
    }
    const region = regions[index]!;
    regions.splice(
      index,
      1,
      ...(region.start < quote.start ? [{ ...region, end: quote.start }] : []),
      { ...region, ...quote },
      ...(quote.end < region.end ? [{ ...region, start: quote.end }] : []),
    );
  }

  return regions;
}
