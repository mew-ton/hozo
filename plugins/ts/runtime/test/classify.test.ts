import assert from "node:assert/strict";
import { test } from "node:test";
import * as $rt from "@hozo/runtime";

const boom = new Error("boom");

test("真がちょうど一つなら、そのケース", () => {
  assert.equal($rt.classify("a.C", [["A", () => false], ["B", () => true]]), "B");
});

test("述語を、並べた順に、すべて呼ぶ。失敗があれば、最初の失敗を投げる", () => {
  const called: string[] = [];
  const call = (name: string, v: boolean | Error) => () => {
    called.push(name);
    if (v instanceof Error) throw v;
    return v;
  };
  const other = new Error("other");
  assert.throws(() => $rt.classify("a.C", [["A", call("A", true)], ["B", call("B", boom)], ["C", call("C", other)]]), boom);
  assert.deepEqual(called, ["A", "B", "C"]);
});

test("真が一つでなければ、分類の誤り。真になったケースの名前を持ち、仕様の例外ではない", () => {
  const e = (() => {
    try {
      $rt.classify("a.C", [["A", () => true], ["B", () => false], ["C", () => true]]);
    } catch (error) {
      return error;
    }
    return undefined;
  })();
  assert.ok(e instanceof $rt.ClassificationError);
  assert.equal(e.classify, "a.C");
  assert.deepEqual(e.hits, ["A", "C"]);
  assert.equal(String(e), "ClassificationError: a.C: どのケースにも当たらない（真: A, C）");
  assert.equal(e instanceof $rt.Exception, false);
  assert.throws(() => $rt.classify("a.C", [["A", () => false]]), (x: unknown) => x instanceof $rt.ClassificationError && x.hits.length === 0);
});

test("非同期の述語は、一つずつ待ち、同じ決まりで決める", async () => {
  const order: string[] = [];
  const later = (name: string, v: boolean) => async () => {
    await new Promise((r) => setTimeout(r, name === "A" ? 5 : 0));
    order.push(name);
    return v;
  };
  assert.equal(await $rt.classifyAsync("a.C", [["A", later("A", false)], ["B", later("B", true)]]), "B");
  assert.deepEqual(order, ["A", "B"]);
  await assert.rejects($rt.classifyAsync("a.C", [["A", async () => { throw boom; }], ["B", async () => true]]), boom);
  await assert.rejects($rt.classifyAsync("a.C", [["A", async () => true], ["B", async () => true]]), $rt.ClassificationError);
});

test("書いていない述語は、ケースの FQN を持つ Unwritten", () => {
  assert.throws(() => $rt.unwritten("a.C.A"), (e: unknown) => e instanceof $rt.Unwritten && String(e) === "Unwritten: a.C.A: まだ中身がない");
});

test("ケースの誤りは、効果・引数・分類・言ったケース・返ったケースを持ち、仕様の例外ではない", () => {
  const e = new $rt.CaseError("pay.settle", "payment", "pay.Standing", ["Held", "Settled"], "Pending");
  assert.deepEqual([e.effect, e.param, e.classify, e.want, e.got], ["pay.settle", "payment", "pay.Standing", ["Held", "Settled"], "Pending"]);
  assert.equal(e.message, "pay.settle の payment: pay.Standing の Held か Settled でなく Pending");
  assert.ok(!(e instanceof $rt.Exception));
});
