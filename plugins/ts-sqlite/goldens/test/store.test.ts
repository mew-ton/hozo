// 期待出力 testdata/tables の <状態>Table を、node:sqlite の DB で動かす: ベースの状態ストアとして渡せ、read と効果が、語彙 db の契約どおりの行を引き、書く。
import { DatabaseSync } from "node:sqlite";
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import type * as $ops from "../../internal/tssql/testdata/tables/expected/gen/shop/ops.js";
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
    joined: $rt.DateTime.parse("2026-01-02T00:00:00.500000000Z"),
    born: $rt.Date.parse("1996-04-01"),
    wakes: $rt.Time.parse("07:30:00.250000000"),
    tags: [{ name: "a" }],
    extra: "v",
    ...over,
  };
}

// デコレータのない read（custom）は、人が継いで書き足す
class Users extends $sqlite.UsersTable {
  custom(): $shop.UserRow[] {
    return this.get();
  }
}

function open(): { users: Users; stocks: $sqlite.StocksTable } {
  const db = new DatabaseSync(":memory:");
  $sqlite.createTables(db);
  return { users: new Users(db), stocks: new $sqlite.StocksTable(db) };
}

test("ベースの状態ストアとして渡せる。足りないメソッドがあれば、渡せない", () => {
  const db = new DatabaseSync(":memory:");
  const users: $ops.UsersState = new Users(db);
  const stocks: $ops.StocksState = new $sqlite.StocksTable(db);
  // @ts-expect-error custom がない
  const bare: $ops.UsersState = new $sqlite.UsersTable(db);
  expect([users, stocks, bare]).toHaveLength(3);
});

test("足した行を、足した順に、同じ値で読み戻す", () => {
  const { users } = open();
  expect(users.isEmpty()).toBe(true);
  const a = user("a");
  const b = user("b", { nickname: "n", extra: { k: ["x"] } });
  users.post(a);
  users.createUser(b);
  expect(users.isEmpty()).toBe(false);
  expect(users.get()).toStrictEqual([a, b]);
});

test("@db.find は一行、なければ undefined", () => {
  const { users } = open();
  users.post(user("a"));
  expect(users.userByEmail($shop.Email.of("a@example.com"))?.id).toBe("a");
  expect(users.userByEmail($shop.Email.of("z@example.com"))).toBeUndefined();
});

test("@db.where のリテラルは、列のしまい方で比べる", () => {
  const { users } = open();
  users.post(user("a", { active: false }));
  users.post(user("b", { nickname: "n" }));
  users.post(user("c", { nickname: "n", age: 31 }));
  expect(users.activeUsers().map((u) => u.id)).toEqual(["b", "c"]);
  expect(users.namedThirty().map((u) => u.id)).toEqual(["b"]);
});

test("@db.latest は、新しい順", () => {
  const { users } = open();
  users.post(user("a", { joined: $rt.DateTime.parse("2026-01-03T00:00:00Z"), age: 20 }));
  users.post(user("b", { joined: $rt.DateTime.parse("2026-01-05T00:00:00Z"), age: 40 }));
  users.post(user("c", { joined: $rt.DateTime.parse("2026-01-04T00:00:00Z"), age: 30 }));
  expect(users.newestUser()?.id).toBe("b");
  expect(users.byAge().map((u) => u.id)).toEqual(["b", "c", "a"]);
});

test("@db.conflict は、一意の制約に当たれば、その例外を投げる", () => {
  const { users } = open();
  users.createUser(user("a"));
  users.createUser(user("b"));
  expect(() => users.createUser(user("a", { email: $shop.Email.of("other@example.com") }))).toThrow($shop.EmailTaken);
  expect(() => users.updateUser(user("b", { email: $shop.Email.of("a@example.com") }))).toThrow($shop.EmailTaken);
  users.updateUser(user("b", { age: 50 }));
  expect(users.userByEmail($shop.Email.of("b@example.com"))?.age).toBe(50);
});

test("@db.update は、キーが同じ行を書き換え、@db.delete は、条件に合う行を消す", () => {
  const { users, stocks } = open();
  users.post(user("u"));
  stocks.post({ owner: "u", sku: "a" });
  stocks.post({ owner: "u", sku: "b" });
  stocks.updateStock({ owner: "u", sku: "a", last: { name: "x" } });
  expect(stocks.stocksOf("u")).toStrictEqual([{ owner: "u", sku: "a", last: { name: "x" } }, { owner: "u", sku: "b" }]);
  stocks.deleteStock("u", "a");
  expect(stocks.get().map((s) => s.sku)).toEqual(["b"]);
});

test("省略可能な列の条件に undefined を渡すと、値のない行が合う", () => {
  const { users } = open();
  users.post(user("a"));
  users.post(user("b", { nickname: "n" }));
  users.deleteNicknamed(undefined);
  expect(users.get().map((u) => u.id)).toEqual(["b"]);
});

test("一意の制約でないエラーは、@db.conflict の例外にせず、そのまま投げる", () => {
  const { users } = open();
  const broken = user("u", { tags: undefined as unknown as $shop.UserRow["tags"] });
  expect(() => users.createUser(broken)).toThrow();
  expect(() => users.createUser(broken)).not.toThrow($shop.EmailTaken);
});
