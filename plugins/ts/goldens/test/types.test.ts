// 期待出力 testdata/types の型と JSON の定数を動かす: 値を JSON から読んで書き戻すと同じ字になり、形の合わない JSON は読めない。
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $app from "../../internal/tsbase/testdata/types/expected/gen/app/types.js";

const roundTrip = <T>(codec: $rt.Codec<T>, text: string) => $rt.json.stringify(codec, $rt.json.parse(codec, text));

const user =
  '{"id":"u1","name":"a","nick":"n","tags":["x","y"],"maybe":["p",null],"born":"2026-01-02T03:04:05Z","wait":1000,' +
  '"birthday":"2026-01-02","alarm":"10:20:30","count":3,"score":0.5,"active":true,"extra":{"k":[1,"v"]},' +
  '"home":{"city":"c"},"homes":[{"city":"d"}],"type":"t","kind":"s","badge":{"label":"b"}}';

test("model: すべてのフィールドを読み、宣言の順に書き戻す", () => {
  expect(roundTrip($app.User, user)).toBe(user);
  const got = $rt.json.parse($app.User, user);
  expect(got.born.toString()).toBe("2026-01-02T03:04:05Z");
  expect(got.wait?.nanoseconds).toBe(1000n);
  expect(got.home.city).toBe("c");
});

test("model: 省略可能なフィールドは、なくても読め、値がなければ書かない", () => {
  const bare = user.replace('"nick":"n",', "").replace('"wait":1000,', "").replace(',"homes":[{"city":"d"}]', "");
  expect(roundTrip($app.User, bare)).toBe(bare);
  expect($rt.json.parse($app.User, bare).nick).toBeUndefined();
});

test("model: 必須のフィールドがない JSON と、型の違う値は読めない", () => {
  expect(() => $rt.json.parse($app.User, user.replace('"name":"a",', ""))).toThrow($rt.JsonError);
  expect(() => $rt.json.parse($app.User, user.replace('"count":3', '"count":"3"'))).toThrow($rt.JsonError);
});

test("model の extends: 元のフィールドに、足したフィールドが続く", () => {
  const text = user.slice(0, -1) + ',"more":1}';
  expect(roundTrip($app.Public, text)).toBe(text);
});

test("リテラルの型のフィールド: 値は宣言のものだけ", () => {
  const marker = '{"tag":"marker","version":2,"ratio":0.5,"on":true}';
  expect(roundTrip($app.Marker, marker)).toBe(marker);
  expect(() => $rt.json.parse($app.Marker, marker.replace("2", "3"))).toThrow($rt.JsonError);
  expect(roundTrip($app.Empty, "{}")).toBe("{}");
});

test("自分を持つ model と、インデックスの model", () => {
  const node = '{"value":1,"next":{"value":2}}';
  expect(roundTrip($app.Node, node)).toBe(node);
  const attrs = '{"a":["1"],"b":[]}';
  expect(roundTrip($app.Attrs, attrs)).toBe(attrs);
  const byKey = '{"k":{"value":1}}';
  expect(roundTrip($app.ByKey, byKey)).toBe(byKey);
});

test("scalar: of で元の型の値から作り、JSON は元の型と同じ", () => {
  const id = $app.Id.of("x");
  expect($rt.json.stringify($app.Id, id)).toBe('"x"');
  expect($rt.json.parse($app.Count, "4")).toBe(4);
  expect(() => $rt.json.parse($app.Count, "1.5")).toThrow($rt.JsonError);
  expect($rt.json.parse($app.Clock, '"01:02:03"').toString()).toBe("01:02:03");
});

test("exception: 仕様の例外の基底を継ぎ、名前は FQN、引数はプロパティ", () => {
  const plain = new $app.Plain();
  expect(plain).toBeInstanceOf($rt.Exception);
  expect(plain.name).toBe("app.Plain");
  const invalid = new $app.Invalid({ reason: "r", at: 1 });
  expect([invalid.reason, invalid.at]).toEqual(["r", 1]);
  const limit = new $app.LimitExceeded({ retryAfter: new $rt.Duration(5n), message_: "m", home: { city: "c" } });
  expect(limit.name).toBe("app.LimitExceeded");
  expect([limit.retryAfter.nanoseconds, limit.message_, limit.home.city]).toEqual([5n, "m", "c"]);
});

test("零値: 必須のフィールドは型の零値、省略可能なフィールドは値なし", () => {
  expect($app.Node.zero()).toEqual({ value: 0 });
});
