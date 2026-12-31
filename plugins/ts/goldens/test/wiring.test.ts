// 期待出力 testdata/wiring の配線を動かす: op の本体が、状態、別の名前空間の op、葉を、書いた順に呼び、値を組んで返す。
import { expect, test } from "vitest";
import * as $api from "../../internal/tsbase/testdata/wiring/expected/gen/ext/api/types.js";
import * as $shop from "../../internal/tsbase/testdata/wiring/expected/gen/shop/ops.js";
import * as $types from "../../internal/tsbase/testdata/wiring/expected/gen/shop/types.js";

const line = (sku: string): $types.Line => ({ sku: $types.Sku.of(sku), qty: 1 });
const current: $types.Order = { kind: "order", id: "cur", lines: [line("c")], total: 1 };

// shop は、呼ばれた口と引数を log に残す依存で作った、名前空間 shop の op。
function shop(token: string | undefined = "tk") {
  const log: unknown[][] = [];
  const deps: $shop.Deps = {
    leaves: { priceOf: (l) => l.qty * 10, level: () => "low", code: (n) => n + 1 },
    token: { isEmpty: () => token === undefined, get: () => (token === undefined ? undefined : $api.Token.of(token)) },
    current: { get: () => (log.push(["current.get"]), current) },
    orders: {
      isEmpty: async () => false,
      get: async () => (log.push(["orders.get"]), [current]),
      orderById: async (id) => (log.push(["orderById", id]), undefined),
      record: async (o) => void log.push(["record", o.id]),
    },
    notices: { isEmpty: () => true, get: () => [], post: (n) => void log.push(["notices.post", n]) },
    "ext.api": {
      stock: async (sku) => (log.push(["stock", sku]), 3),
      find: (q) => (log.push(["find", q]), "found"),
      ping: (auth) => (log.push(["ping", auth]), "pong"),
      logout: (t) => void log.push(["logout", t]),
      log: (msg, tag) => void log.push(["log", msg, tag]),
    },
  };
  return { ops: $shop.create(deps), log };
}

test("呼び出し: read、別の名前空間の op、効果、組み込みの効果を、書いた順に呼ぶ", async () => {
  const { ops, log } = shop();
  const order: $types.Order = { kind: "order", id: "o1", lines: [], total: 0 };
  await expect(ops.place(order)).resolves.toBe(order);
  expect(log).toEqual([
    ["orderById", "o1"],
    ["stock", 'a"b\\c\n'],
    ["record", "o1"],
    ["notices.post", { level: "high", contact: { kind: "Code", value: 7 } }],
  ]);
});

test("状態の参照: 文ごとに読み直す", () => {
  const { ops, log } = shop();
  expect(ops.twice()).toEqual(current.lines);
  expect(log).toEqual([["current.get"], ["current.get"]]);
});

test("値: 省略可能を通るパスは止まらず、レコードは書いたフィールドと期間の値を持つ", () => {
  const { ops } = shop();
  const order: $types.Order = { kind: "order", id: "o", lines: [], total: 0 };
  const got = ops.values(order, undefined, "alt", "high", undefined);
  expect(got).toMatchObject({ kind: "order", id: "o", lines: [], previous: order, total: 3 });
  expect(got.wait?.nanoseconds).toBe(1500000000n);
});

test("文: disjoint の値、for の中の効果、状態の値を読む", async () => {
  const { ops, log } = shop();
  const order: $types.Order = { kind: "order", id: "o", lines: [line("a"), line("b")], total: 0 };
  await expect(ops.summarize(order, { ...line("f"), qty: 4 }, 0)).resolves.toBe(40);
  expect(log).toEqual([["orderById", "o"], ["record", "o"], ["record", "o"], ["orders.get"]]);
  expect(ops.tally([line("a"), { ...line("b"), qty: 2 }])).toEqual([10, 20]);
});

test("bind: 状態 token を、引数そのもの、レコードの中、渡していない引数の中に埋める", () => {
  const { ops, log } = shop();
  expect(ops.signOut()).toBe("pong");
  expect(log).toEqual([
    ["logout", "tk"],
    ["find", { auth: { token: "tk", locale: "en" }, id: "1" }],
    ["ping", { token: "tk" }],
  ]);
});

test("値の残り: 葉の値を選択肢に包み、省略可能な引数を渡さず、文字を逃がす", () => {
  const { ops, log } = shop();
  expect(ops.rest(line("x"), 5)).toEqual([{ kind: "Code", value: 5 }, { kind: "Email", value: "a" }, { kind: "Off" }]);
  expect(log).toEqual([
    ["log", "t\tb\u0001\u2028", undefined],
    ["log", "x", undefined],
  ]);
});

test("返らない呼び出し: 例外を投げ、その前の効果は動く", async () => {
  const { ops, log } = shop();
  expect(() => ops.guard()).toThrow($types.Unauthorized);
  await expect(ops.stop()).rejects.toThrow($types.Unauthorized);
  expect(log).toEqual([["current.get"], ["record", "cur"]]);
});
