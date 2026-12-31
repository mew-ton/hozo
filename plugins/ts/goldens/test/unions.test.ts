// 期待出力 testdata/unions の union を動かす: JSON から、宣言の決め手（値、印、フィールド）でアームを選び、書き戻すと同じ字になる。
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $app from "../../internal/tsbase/testdata/unions/expected/gen/types.js";

const parse = <T>(codec: $rt.Codec<T>, text: string) => $rt.json.parse(codec, text);
const write = <T>(codec: $rt.Codec<T>, value: T) => $rt.json.stringify(codec, value);

test("すべてリテラルの union: 値そのもので、宣言にない値は読めない", () => {
  expect(parse($app.Severity, '"warning"')).toBe("warning");
  expect(parse($app.Severity, "2")).toBe(2);
  expect(() => parse($app.Severity, '"info"')).toThrow($rt.JsonError);
  expect(write($app.Severity, "error")).toBe('"error"');
});

test("印で見分ける union: 印の値で model を選び、リテラルのアームは値そのもの", () => {
  expect(parse($app.Type, '{"kind":"core","name":"x"}')).toEqual({ kind: "core", name: "x" });
  expect(parse($app.Type, '{"kind":"list","of":"y"}')).toEqual({ kind: "list", of: "y" });
  expect(parse($app.Type, '"any"')).toBe("any");
  expect(() => parse($app.Type, '{"kind":"map","of":"y"}')).toThrow($rt.JsonError);
  expect(write($app.Type, { kind: "list", of: "y" })).toBe('{"kind":"list","of":"y"}');
});

test("フィールドで見分ける union: 持つフィールドでアームを選び、値は { kind, value } に包む", () => {
  const ready = '{"items":[{"id":"a"}]}';
  expect(parse($app.OrderPage, ready)).toEqual({ kind: "Ready", value: { items: [{ id: "a" }] } });
  expect(write($app.OrderPage, parse($app.OrderPage, ready))).toBe(ready);
  const waiting = parse($app.OrderPage, '{"since":"2026-01-01T00:00:00Z"}');
  expect(waiting.kind).toBe("Waiting");
  expect(parse($app.OrderPage, '"empty"')).toEqual({ kind: "Empty" });
  expect(write($app.OrderPage, { kind: "Empty" })).toBe('"empty"');
});

test("JSON から決められない union: 書けるが、読めない", () => {
  expect(write($app.Contact, { kind: "Phone", value: "1" })).toBe('"1"');
  expect(() => parse($app.Contact, '"1"')).toThrow($rt.JsonError);
  expect(write($app.Maybe, { kind: "None" })).toBe('"none"');
  expect(() => parse($app.Maybe, '"none"')).toThrow($rt.JsonError);
});
