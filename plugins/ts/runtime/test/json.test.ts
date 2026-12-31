import assert from "node:assert/strict";
import { inspect } from "node:util";
import { test } from "node:test";
import * as $rt from "@hozo/runtime";

const parse = <T>(c: $rt.Codec<T>, text: string) => $rt.json.parse(c, text);
const write = <T>(c: $rt.Codec<T>, v: T) => $rt.json.stringify(c, v);
const fails = (f: () => unknown) => assert.throws(f, $rt.JsonError);

test("int は、64 ビットの範囲の、整数の形の数だけを読む", () => {
  assert.equal(parse($rt.int, "42"), 42);
  assert.equal(Object.is(parse($rt.int, "-0"), 0), true);
  assert.equal(parse($rt.int, "9223372036854775807"), 9223372036854775807);
  for (const bad of ["1.0", "1e2", "-0.0", "9223372036854775808", '"1"', "true"]) {
    fails(() => parse($rt.int, bad));
  }
  assert.equal(write($rt.int, 2 ** 60), "1152921504606846976");
  fails(() => write($rt.int, 1.5));
  fails(() => write($rt.int, 2 ** 64));
});

test("float は、倍精度の範囲の数を読み、数でない値は書けない", () => {
  assert.equal(parse($rt.float, "1e2"), 100);
  fails(() => parse($rt.float, "1e400"));
  fails(() => write($rt.float, NaN));
  fails(() => write($rt.float, Infinity));
  assert.equal(write($rt.float, 0.5), "0.5");
});

test("リテラルの型は、数を丸めずに比べる", () => {
  assert.equal(parse($rt.literal(2), "2.0"), 2);
  assert.equal(parse($rt.literal(2), "2e0"), 2);
  fails(() => parse($rt.literal(2), "2.0000000000000001"));
  fails(() => parse($rt.literal(9007199254740992), "9007199254740993"));
  fails(() => parse($rt.literal(0), "1e99999999999999999999"));
  assert.equal(parse($rt.literal(0), "0e99999999999999999999"), 0);
  fails(() => parse($rt.literal("a"), '"b"'));
});

test("unknown は、数の字を変えずに書き戻し、全体の null を読まない", () => {
  const text = '{"a":123456789012345678901234567890,"b":[1e400,0.10,null],"c":"x"}';
  assert.equal(write($rt.unknown, parse($rt.unknown, text)), text);
  fails(() => parse($rt.unknown, "null"));
});

interface Item {
  id: string;
  note?: string;
  tags: string[];
  tag: "item";
}
const Item: $rt.Codec<Item> = $rt.model("t.Item", () => ({
  id: $rt.string,
  note: $rt.optional($rt.string),
  tags: $rt.array($rt.string),
  tag: $rt.literal("item"),
}));

test("model は、省略可能なフィールドだけ、キーがないことと null を「ない」と読む", () => {
  assert.deepEqual(parse(Item, '{"id":"a","note":null,"tags":null,"tag":"item","x":1}'), { id: "a", tags: [], tag: "item" });
  assert.equal(write(Item, { id: "a", tags: [], tag: "item" }), '{"id":"a","tags":[],"tag":"item"}');
  assert.equal(write(Item, { id: "a", note: "n", tags: ["x"], tag: "item" }), '{"id":"a","note":"n","tags":["x"],"tag":"item"}');
  fails(() => parse(Item, '{"note":"n","tags":[],"tag":"item"}'));
  fails(() => parse(Item, '{"id":"a","tags":[]}'));
  fails(() => parse(Item, '{"id":null,"tags":[],"tag":"item"}'));
  fails(() => parse(Item, '{"id":"a","tags":[null],"tag":"item"}'));
  fails(() => parse(Item, "null"));
  assert.deepEqual(parse($rt.array($rt.optional($rt.string)), '["a",null]'), ["a", undefined]);
  assert.equal(write($rt.array($rt.optional($rt.string)), ["a", undefined]), '["a",null]');
});

type Id = $rt.Scalar<string, "t.Id">;
const Id: $rt.ScalarCodec<Id, string> = $rt.scalar("t.Id", $rt.string);
type ById = $rt.Index<Id, number>;
const ById: $rt.Codec<ById> = $rt.index("t.ById", () => [Id, $rt.int]);

test("scalar とインデックスの model", () => {
  assert.equal(write(Id, Id.of("x")), '"x"');
  assert.deepEqual(parse(ById, '{"a":1,"b":2}'), { a: 1, b: 2 });
  assert.equal(write(ById, { [Id.of("a")]: 1 } as ById), '{"a":1}');
  fails(() => parse(ById, '{"a":null}'));
});

type Severity = "error" | "warning" | 2;
const Severity: $rt.Codec<Severity> = $rt.literals("t.Severity", ["error", "warning", 2]);

interface CoreType {
  kind: "core";
}
const CoreType: $rt.Codec<CoreType> = $rt.model("t.CoreType", () => ({ kind: $rt.literal("core") }));
interface ListType {
  kind: "list";
  of: string;
}
const ListType: $rt.Codec<ListType> = $rt.model("t.ListType", () => ({ kind: $rt.literal("list"), of: $rt.string }));
type Type = CoreType | ListType | "any";
const Type: $rt.Codec<Type> = $rt.marked("t.Type", "kind", () => [CoreType, ListType, $rt.literal("any")]);

test("リテラルの型の和と、印で見分ける union", () => {
  assert.equal(parse(Severity, "2.0"), 2);
  fails(() => parse(Severity, '"info"'));
  assert.deepEqual(parse(Type, '{"kind":"list","of":"x"}'), { kind: "list", of: "x" });
  assert.equal(parse(Type, '"any"'), "any");
  fails(() => parse(Type, '{"kind":"map"}'));
  fails(() => parse(Type, '{"of":"x"}'));
  assert.equal(write(Type, { kind: "core" }), '{"kind":"core"}');
  assert.equal(write(Type, "any"), '"any"');
});

interface Ready {
  items: string[];
}
const Ready: $rt.Codec<Ready> = $rt.model("t.Page.Ready", () => ({ items: $rt.array($rt.string) }));
interface Waiting {
  since: string;
}
const Waiting: $rt.Codec<Waiting> = $rt.model("t.Page.Waiting", () => ({ since: $rt.string }));
interface Done {
  at: string;
}
const Done: $rt.Codec<Done> = $rt.model("t.Page.Done", () => ({ at: $rt.string }));
type Page = { kind: "Ready"; value: Ready } | { kind: "Waiting"; value: Waiting } | { kind: "Empty" };
const Page: $rt.Codec<Page> = $rt.union("t.Page", () => ({ Ready, Waiting, Empty: $rt.literal("empty") }), $rt.byFields({ Ready: ["items"], Waiting: ["since"] }));
type Shut = { kind: "Done"; value: Done } | { kind: "Closed" };
const Shut: $rt.Codec<Shut> = $rt.union("t.Shut", () => ({ Done, Closed: $rt.literal("closed") }), $rt.unreadable);
type Contact = { kind: "Email"; value: string } | { kind: "Phone"; value: string };
const Contact: $rt.Codec<Contact> = $rt.union("t.Contact", () => ({ Email: $rt.string, Phone: $rt.string }), $rt.unreadable);

test("kind を持つ union は、固有フィールドで見分け、読めない union は書けるが読めない", () => {
  assert.deepEqual(parse(Page, '{"since":"x"}'), { kind: "Waiting", value: { since: "x" } });
  assert.deepEqual(parse(Page, '"empty"'), { kind: "Empty" });
  assert.deepEqual(parse(Page, '{"items":["a"]}'), { kind: "Ready", value: { items: ["a"] } });
  fails(() => parse(Page, '{"since":"x","items":[]}'));
  fails(() => parse(Page, "{}"));
  fails(() => parse(Page, '"full"'));
  assert.equal(write(Shut, { kind: "Closed" }), '"closed"');
  fails(() => parse(Shut, '"closed"'));
  fails(() => parse(Shut, '{"at":"x"}'));
  assert.equal(write(Page, { kind: "Ready", value: { items: [] } }), '{"items":[]}');
  assert.equal(write(Page, { kind: "Empty" }), '"empty"');
  assert.equal(write(Contact, { kind: "Phone", value: "1" }), '"1"');
  fails(() => parse(Contact, '"1"'));
});

class LimitExceeded extends $rt.Exception {
  declare readonly retryAfter: number;
  declare readonly message_: string;

  constructor(args: { retryAfter: number; message_: string }) {
    super("t.LimitExceeded", args);
  }
}

test("例外の表示は FQN だけで、引数は列挙しない", () => {
  const e = new LimitExceeded({ retryAfter: 3, message_: "secret" });
  assert.equal(e instanceof Error, true);
  assert.equal(e.retryAfter, 3);
  assert.equal(String(e), "t.LimitExceeded");
  assert.equal(e.message, "");
  assert.deepEqual(Object.keys(e), []);
  assert.equal(inspect(e).includes("secret"), false);
});

test("まだ中身がない関数の失敗は、FQN を持ち、仕様の例外ではない", () => {
  const e = new $rt.Unwritten("server.priceOf");
  assert.equal(String(e), "Unwritten: server.priceOf: まだ中身がない");
  assert.equal(e instanceof $rt.Exception, false);
});

test("分類の誤りは、分類の FQN を持ち、仕様の例外ではない", () => {
  const e = new $rt.ClassificationError("app.Kind");
  assert.equal(String(e), "ClassificationError: app.Kind: どのケースにも当たらない");
  assert.equal(e.classify, "app.Kind");
  assert.equal(e instanceof $rt.Exception, false);
});

test("ランタイムの日時の型", () => {
  assert.equal(write($rt.datetime, parse($rt.datetime, '"2026-02-28T23:59:59.5+09:00"')), '"2026-02-28T23:59:59.5+09:00"');
  for (const bad of ['"2026-02-29T00:00:00Z"', '"2026-01-01t00:00:00Z"', '"2026-01-01T00:00:00z"', '"2026-01-01T23:59:60Z"', '"2026-01-01T00:00:00"']) {
    fails(() => parse($rt.datetime, bad));
  }
  assert.equal(write($rt.time, parse($rt.time, '"09:30:00.500"')), '"09:30:00.5"');
  assert.equal(write($rt.time, parse($rt.time, '"09:30:00.000"')), '"09:30:00"');
  fails(() => parse($rt.time, '"24:00:00"'));
  assert.equal(write($rt.date, parse($rt.date, '"2024-02-29"')), '"2024-02-29"');
  fails(() => parse($rt.date, '"2023-02-29"'));
  assert.equal(parse($rt.duration, "9223372036854775807").nanoseconds, 9223372036854775807n);
  fails(() => parse($rt.duration, "1.5"));
});

test("読めない JSON の字", () => {
  fails(() => parse($rt.string, "{"));
});
