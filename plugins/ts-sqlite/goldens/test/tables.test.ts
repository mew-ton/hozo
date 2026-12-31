// 期待出力 testdata/tables の sqlite.ts を、node:sqlite の DB で動かす: 列の値が go-sqlite と同じ形になり、reset がどの表も空にする。
import { DatabaseSync } from "node:sqlite";
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $shop from "../../internal/tssql/testdata/tables/expected/gen/shop/types.js";
import * as $sqlite from "../../internal/tssql/testdata/tables/expected/gen/shop/sqlite.js";

function user(id: string, over: Partial<$shop.UserRow> = {}): $shop.UserRow {
  return {
    id,
    email: $shop.Email.of(`${id}@example.com`),
    age: 30,
    wait: new $rt.Duration(1500n),
    score: 0.5,
    active: true,
    joined: $rt.DateTime.parse("2026-01-02T09:00:00.5+09:00"),
    born: $rt.Date.parse("1996-04-01"),
    wakes: $rt.Time.parse("07:30:00.25"),
    tags: [{ name: "a" }],
    extra: { k: "v" },
    ...over,
  };
}

function open(): DatabaseSync {
  const db = new DatabaseSync(":memory:");
  $sqlite.createTables(db);
  return db;
}

test("列の値は、go-sqlite のしまい方と同じ形", () => {
  const db = open();
  $sqlite.insertUsers(db, user("u1"));
  expect(db.prepare('SELECT * FROM "users"').get()).toEqual({
    id: "u1",
    email: "u1@example.com",
    age: 30,
    wait: 1500,
    score: 0.5,
    active: 1,
    joined: "2026-01-02T00:00:00.500000000Z",
    born: "1996-04-01",
    wakes: "07:30:00.250000000",
    tags: '[{"name":"a"}]',
    extra: '{"k":"v"}',
    nickname: null,
  });
});

test("日時は、時差を引いて UTC にし、日をまたいでも合う", () => {
  const db = open();
  $sqlite.insertUsers(db, user("u1", { joined: $rt.DateTime.parse("2026-01-01T00:30:00-01:00"), nickname: "n" }));
  expect(db.prepare('SELECT "joined", "nickname" FROM "users"').get()).toEqual({ joined: "2026-01-01T01:30:00.000000000Z", nickname: "n" });
});

test("省略可能な列は、値がなければ null、あれば同じ形", () => {
  const db = open();
  $sqlite.insertUsers(db, user("u1"));
  $sqlite.insertStocks(db, { owner: "u1", sku: "a" });
  $sqlite.insertStocks(db, { owner: "u1", sku: "b", last: { name: "x" } });
  expect(db.prepare('SELECT * FROM "stocks" ORDER BY "sku"').all()).toEqual([
    { owner: "u1", sku: "a", last: null },
    { owner: "u1", sku: "b", last: '{"name":"x"}' },
  ]);
});

test("reset は、参照の順を問わず、どの表も空にする", () => {
  const db = open();
  $sqlite.insertUsers(db, user("u1"));
  $sqlite.insertStocks(db, { owner: "u1", sku: "a" });
  $sqlite.reset(db);
  expect(db.prepare('SELECT COUNT(*) AS n FROM "users"').get()).toEqual({ n: 0 });
  expect(db.prepare('SELECT COUNT(*) AS n FROM "stocks"').get()).toEqual({ n: 0 });
});

test("外部キーは効いている: 指す先のない行は入らない", () => {
  const db = open();
  expect(() => $sqlite.insertStocks(db, { owner: "nobody", sku: "a" })).toThrow(/FOREIGN KEY/);
});

test("外部キーが効いていない db では、表を作らない", () => {
  const db = new DatabaseSync(":memory:", { enableForeignKeyConstraints: false });
  expect(() => $sqlite.createTables(db)).toThrow(/PRAGMA foreign_keys is off/);
});
