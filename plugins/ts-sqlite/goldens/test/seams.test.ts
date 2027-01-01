// 期待出力 testdata/tables の DbSeams を、ベースの create に渡して動かす: @db.transaction の op が DB にすることは、一つのトランザクションで起きる。
import { DatabaseSync } from "node:sqlite";
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $ops from "../../internal/tssql/testdata/tables/expected/gen/shop/ops.js";
import * as $shop from "../../internal/tssql/testdata/tables/expected/gen/shop/types.js";
import * as $sqlite from "../../internal/tssql/testdata/tables/expected/gen/shop/sqlite.js";

function user(id: string): $shop.UserRow {
  return {
    id,
    email: $shop.Email.of(`${id}@example.com`),
    age: 30,
    wait: new $rt.Duration(0n),
    score: 0,
    active: true,
    joined: $rt.DateTime.parse("2026-01-02T00:00:00Z"),
    born: $rt.Date.parse("1996-04-01"),
    wakes: $rt.Time.parse("07:30:00"),
    tags: [],
    extra: "v",
  };
}

class Users extends $sqlite.UsersTable {
  custom(): $shop.UserRow[] {
    return this.get();
  }
}

function setup(leaves: (ops: () => $ops.Ops, users: Users) => Partial<$ops.Leaves> = () => ({})) {
  const db = new DatabaseSync(":memory:");
  $sqlite.createTables(db);
  const users = new Users(db);
  const stocks = new $sqlite.StocksTable(db);
  // シームの実装は、ほかのトランスパイラの分と一つにまとめられる
  const ops: $ops.Ops = $ops.create({ leaves: leaves(() => ops, users), users, stocks, seams: { ...new $sqlite.DbSeams(db) } });
  return { db, ops, users, stocks };
}

test("中身が成功すれば、したことがすべて残る", () => {
  const { ops, users, stocks } = setup();
  ops.register(user("a"), { owner: "a", sku: "x" });
  expect(users.get().map((u) => u.id)).toEqual(["a"]);
  expect(stocks.get().map((s) => s.sku)).toEqual(["x"]);
});

test("中身が投げれば、したことがどれも残らず、そのまま投げる", () => {
  const { db, ops, users } = setup();
  expect(() => ops.register(user("a"), { owner: "nobody", sku: "x" })).toThrow(/FOREIGN KEY/);
  expect(users.isEmpty()).toBe(true);
  expect(db.isTransaction).toBe(false);
});

test("戻り値と引数を、そのまま渡す", () => {
  const { ops } = setup((_, users) => ({
    rename: (id, body) => {
      users.post({ ...user(id), nickname: body });
      return users.userByEmail($shop.Email.of(`${id}@example.com`));
    },
  }));
  expect(ops.rename("a", "n")?.nickname).toBe("n");
});

test("入れ子: 内側が投げれば、内側がしたことだけが消え、外側は続く", () => {
  const { db, ops, users } = setup((ops, users) => ({
    rename: (id) => {
      expect(() => ops().register(user("inner"), { owner: "nobody", sku: "x" })).toThrow(/FOREIGN KEY/);
      users.post(user(id));
      return undefined;
    },
  }));
  ops.rename("outer", "");
  expect(users.get().map((u) => u.id)).toEqual(["outer"]);
  expect(db.isTransaction).toBe(false);
});

test("入れ子: 内側が成功しても、外側が投げれば、どれも残らない", () => {
  const { db, ops, users, stocks } = setup((ops) => ({
    rename: () => {
      ops().register(user("inner"), { owner: "inner", sku: "x" });
      throw new Error("outer");
    },
  }));
  expect(() => ops.rename("a", "")).toThrow("outer");
  expect(users.isEmpty()).toBe(true);
  expect(stocks.isEmpty()).toBe(true);
  expect(db.isTransaction).toBe(false);
});
