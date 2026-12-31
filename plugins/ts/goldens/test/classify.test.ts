// 期待出力 testdata/classify の分類を動かす: 人が書いた述語のうち、真になったちょうど一つのケースでアームが決まる。as の型に当たらない値には述語を呼ばない。
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $bill from "../../internal/tsbase/testdata/classify/expected/gen/bill/ops.js";
import * as $ops from "../../internal/tsbase/testdata/classify/expected/gen/shop/ops.js";
import * as $shop from "../../internal/tsbase/testdata/classify/expected/gen/shop/types.js";

const item: $shop.Item = { sku: "yamada" };
const warranty: $shop.WarrantyKindCases = { standard: (v) => v.sku !== "yamada", yamada: (v) => v.sku === "yamada" };

// shop は、葉と状態を log に残す依存で作った、名前空間 shop の op。分類の述語は cases で差し替える。
function shop(cases: Partial<$ops.Deps> = {}, shopping = true) {
  const log: unknown[] = [];
  const deps: $ops.Deps = {
    leaves: {
      latest: () => item,
      note: (t) => void log.push(t),
      count: (n) => void log.push(n),
      mark: (l) => void log.push(["mark", l]),
      keep: (p) => void log.push(["keep", p]),
      keepAll: (items) => void log.push(["keepAll", items.length]),
    },
    carts: { isEmpty: () => !shopping, get: () => [] },
    orders: { isEmpty: () => shopping, get: () => (log.push("orders.get"), [item]) },
    checkout: { shopping: () => shopping, ordered: () => !shopping, placeOrder: () => void log.push("placeOrder") },
    lane: { get: () => "low", raise: () => undefined },
    remote: { isEmpty: async () => false, get: async () => [item] },
    stock: { inStock: async () => true, outOfStock: async () => false },
    "shop.Freshness": { fresh: () => false, stale: () => true },
    "shop.Grade": { top: () => true, other: (v) => v !== "high" },
    "shop.Life": { live: (v) => v?.kind === "Dog", kept: (v) => v?.kind !== "Dog" },
    "shop.Sort": { named: () => true, counted: () => true, unnamed: () => true, stocked: () => true, rest: () => false },
    "shop.Toggle": { on: () => true, off: (v) => !v },
    "shop.WarrantyKind": warranty,
    ...cases,
  };
  return { ops: $ops.create(deps), log };
}

test("値の分類: 真になったケースのアームが動く", () => {
  const { ops, log } = shop();
  expect(ops.kind(item)).toBe("yamada");
  expect(ops.kind({ sku: "x" })).toBe("standard");
  expect(ops.fresh()).toBe("stale");
  ops.graded("high");
  ops.graded("low");
  expect(log).toEqual([["mark", "high"]]);
});

test("真のケースが一つでないと分類の誤り、書いていない述語を呼べば Unwritten", () => {
  expect(() => shop({ "shop.WarrantyKind": { standard: () => true, yamada: () => true } }).ops.kind(item)).toThrow($rt.ClassificationError);
  expect(() => shop({ "shop.WarrantyKind": { standard: () => false, yamada: () => false } }).ops.kind(item)).toThrow($rt.ClassificationError);
  expect(() => shop({ "shop.WarrantyKind": { standard: () => false } }).ops.kind(item)).toThrow($rt.Unwritten);
});

test("as の型: 選択肢が合わないケースの述語は呼ばず、不在ケースは値がないことで決まる", () => {
  const { ops, log } = shop();
  ops.sorted({ kind: "Dog", value: "d" });
  ops.sorted({ kind: "Count", value: 2 });
  ops.sorted({ kind: "None" });
  ops.sorted({ kind: "Thing", value: { sku: "s" } });
  ops.alive({ kind: "Dog", value: "d" });
  ops.alive({ kind: "Cat", value: "c" });
  ops.alive(undefined);
  expect(log).toEqual(["d", 2, "none", "s", ["keep", { kind: "Dog", value: "d" }]]);
  expect(shop().ops.toggled(false)).toBe("x");
});

test("状態の分類: 述語は状態の口、遷移の効果は状態の口を呼ぶ。非同期の状態は await で分ける", async () => {
  const shopping = shop();
  shopping.ops.checkout();
  expect(shopping.log).toEqual(["placeOrder"]);
  const ordered = shop({}, false);
  ordered.ops.checkout();
  expect(ordered.log).toEqual(["orders.get", ["keepAll", 1], "orders.get", ["keepAll", 1]]);
  await expect(shop().ops.stocked()).resolves.toBe(true);
});

test("別の名前空間の分類: 述語は、使う側の依存で渡す", () => {
  expect($bill.create({ "shop.WarrantyKind": warranty }).price(item)).toBe(2);
});
