// 期待出力 testdata/browser を、Temporal を持つ Node.js で動かす: 対象がブラウザの日時は、Temporal の型で読み書きする。
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $app from "../../../internal/tsbase/testdata/browser/expected/gen/app/types.js";

test("model の日時のフィールドは Temporal の型で、書き戻すと同じ字", () => {
  const text =
    '{"at":"2026-02-28T23:59:59.5+09:00","length":1000,"day":"2026-03-01","start":"09:30:00","stamp":"2026-01-01T00:00:00+00:00","place":{"name":"p"}}';
  const slot = $rt.json.parse($app.Slot, text);
  expect(slot.at).toBeInstanceOf($rt.Temporal.ZonedDateTime);
  expect(slot.day).toBeInstanceOf($rt.Temporal.PlainDate);
  expect(slot.stamp).toBeInstanceOf($rt.Temporal.ZonedDateTime);
  expect($rt.json.stringify($app.Slot, slot)).toBe(text);
});
