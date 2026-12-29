import { expect, test, vi } from "vite-plus/test";

import {
  stillwindClassNameObjectMergeChecked,
  stillwindClassNameObjectToFragmentChecked,
  stillwindClassObjectForwardArraysChecked,
  stillwindClassObjectForwardChecked,
  stillwindClassObjectMergeChecked,
  stillwindClsxChecked,
  stillwindCssValueChecked,
  stillwindRefClassChecked,
} from "./checked.ts";
import {
  stillwindClassNameObjectClassKey,
  stillwindClassNameObjectMerge,
  stillwindClassNameObjectToFragment,
  stillwindClassStringStyleKey,
} from "./formats.ts";

test("checked ref reads evaluate .c once and reject malformed ref records", () => {
  const read = vi.fn(() => "marker");
  expect(
    stillwindRefClassChecked({
      get c() {
        return read();
      },
    }),
  ).toBe("marker");
  expect(read).toHaveBeenCalledTimes(1);
  for (const value of [null, undefined, "marker", {}, { c: 7 }, { c: "" }]) {
    expect(() => stillwindRefClassChecked(value)).toThrow(/class token in .c/);
  }
});

test("checked class concatenation retains external-class input conventions", () => {
  expect(
    stillwindClsxChecked("a", [false, true, null, undefined, 7, 1n, { b: true, c: false }]),
  ).toBe("a 7 1 b");
  for (const value of [Symbol("class"), () => "class", ["a", Symbol("class")]]) {
    expect(() => stillwindClsxChecked(value)).toThrow(/unsupported class value/);
  }
});

test("production and development runtimes share keys and valid materialization", () => {
  const fragment = stillwindClassNameObjectToFragment({
    className: "a",
    style: { color: "red" },
  });
  expect(stillwindClassNameObjectToFragmentChecked(fragment)).toEqual(fragment);
  expect(stillwindClassNameObjectMergeChecked(fragment)).toEqual(
    stillwindClassNameObjectMerge(fragment),
  );
  for (const value of ["a", true, 0]) {
    expect(() => stillwindClassNameObjectToFragmentChecked(value)).toThrow(
      /materialized props object/,
    );
  }
  expect(() =>
    stillwindClassNameObjectMergeChecked({
      [stillwindClassNameObjectClassKey]: 7,
    }),
  ).toThrow(/non-string/);
  expect(() =>
    stillwindClassNameObjectMergeChecked({
      [stillwindClassStringStyleKey]: {},
    }),
  ).toThrow(/different runtime/);
  expect(stillwindClassNameObjectMerge({ [stillwindClassNameObjectClassKey]: "a" })).toEqual({
    className: "a",
  });
});

test("checked forwarding rejects values that the framework cannot apply", () => {
  expect(stillwindClassObjectForwardChecked(null)).toStrictEqual({});
  expect(
    stillwindClassObjectMergeChecked(
      stillwindClassObjectForwardArraysChecked({ class: "a", style: false }),
    ),
  ).toStrictEqual({ class: "a" });
  expect(() => stillwindClassObjectForwardChecked("x")).toThrow(/as an object/);
  expect(() => stillwindClassObjectForwardChecked({ class: Symbol("x") })).toThrow(
    /unsupported class value/,
  );
  expect(() => stillwindClassObjectForwardChecked({ style: ["margin:0"] })).toThrow(
    /string or an object/,
  );
  expect(
    stillwindClassObjectMergeChecked(
      stillwindClassObjectForwardArraysChecked({ style: ["margin:0"] }),
    ),
  ).toStrictEqual({ style: ["margin:0"] });
});

test("checked CSS values reject NaN and keep infinite numbers", () => {
  expect(() => stillwindCssValueChecked(Number.NaN)).toThrow(/NaN/);
  expect(stillwindCssValueChecked(Infinity)).toBe("Infinity");
  expect(stillwindCssValueChecked(undefined)).toBeUndefined();
});
