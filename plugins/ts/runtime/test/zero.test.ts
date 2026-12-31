import assert from "node:assert/strict";
import { test } from "node:test";
import * as $rt from "@hozo/runtime";

interface Item {
  id: string;
  n: number;
  tags: string[];
  note?: string | undefined;
  on: boolean;
}

const Item = $rt.model<Item>("a.Item", () => ({ id: $rt.string, n: $rt.int, tags: $rt.array($rt.string), note: $rt.optional($rt.string), on: $rt.boolean }));

test("model の零値は、省略可能でないフィールドごとの零値", () => {
  assert.deepEqual(Item.zero(), { id: "", n: 0, tags: [], on: false });
});

test("union の零値は、最初の選択肢の零値", () => {
  type U = { kind: "A"; value: Item } | { kind: "B" };
  const U = $rt.union<U>("a.U", () => ({ A: Item, B: $rt.literal("b") }), $rt.byFields({ A: ["id"] }));
  assert.deepEqual(U.zero(), { kind: "A", value: Item.zero() });
  const L = $rt.union<U>("a.U", () => ({ B: $rt.literal("b"), A: Item }), $rt.byFields({ A: ["id"] }));
  assert.deepEqual(L.zero(), { kind: "B" });
  assert.equal($rt.literals<"x" | "y">("a.L", ["x", "y"]).zero(), "x");
  assert.deepEqual($rt.marked<Item>("a.M", "id", () => [Item]).zero(), Item.zero());
});

test("ほかの型の零値", () => {
  assert.equal($rt.float.zero(), 0);
  assert.equal($rt.unknown.zero(), "");
  assert.equal($rt.optional($rt.int).zero(), undefined);
  assert.equal($rt.literal(3).zero(), 3);
  assert.equal($rt.scalar<string & { readonly s: unique symbol }, string>("a.S", $rt.string).zero(), "");
  assert.deepEqual($rt.index<Record<string, number>>("a.I", () => [$rt.string, $rt.int]).zero(), {});
  assert.equal(String($rt.datetime.zero()), "1970-01-01T00:00:00Z");
  assert.equal(String($rt.date.zero()), "1970-01-01");
  assert.equal(String($rt.time.zero()), "00:00:00");
  assert.equal($rt.duration.zero().nanoseconds, 0n);
});
