import assert from "node:assert/strict";
import { test } from "node:test";
import * as $rt from "@hozo/runtime";

class Busy extends $rt.Exception {
  constructor() {
    super("a.Busy", {});
  }
}

test("expectThrown は、待った例外を返す。同期で投げても、Promise が拒否されても", async () => {
  const busy = new Busy();
  assert.equal(await $rt.expectThrown("a.Busy", Busy, () => { throw busy; }), busy);
  assert.equal(await $rt.expectThrown("a.Busy", Busy, () => Promise.reject(busy)), busy);
});

test("expectThrown は、投げないか、ほかの値を投げれば、TestFailure", async () => {
  await assert.rejects($rt.expectThrown("a.Busy", Busy, () => 1), (e) => e instanceof $rt.TestFailure && e.message === "例外 a.Busy を待ったが、投げられなかった");
  const other = new Error("other");
  await assert.rejects($rt.expectThrown("a.Busy", Busy, () => { throw other; }), (e) => e instanceof $rt.TestFailure && e.cause === other);
});

test("expectCase は、待ったケースのどれでもなければ、TestFailure", () => {
  $rt.expectCase("a.C", ["A", "B"], "B");
  assert.throws(() => $rt.expectCase("a.C", ["A", "B"], "C"), (e) => e instanceof $rt.TestFailure && e.message === "a.C の A か B を待ったが、C だった");
});

test("expectCalls は、回数が違えば、TestFailure", () => {
  $rt.expectCalls(1, 1);
  assert.throws(() => $rt.expectCalls(1, 0), (e) => e instanceof $rt.TestFailure && e.message === "中身が 1 回呼ばれるのを待ったが、0 回だった");
});

test("thrownBy は、投げた値か、拒否の理由を返す。投げなければ undefined", async () => {
  const busy = new Busy();
  assert.equal(await $rt.thrownBy(() => { throw busy; }), busy);
  assert.equal(await $rt.thrownBy(() => Promise.reject(busy)), busy);
  assert.equal(await $rt.thrownBy(() => 1), undefined);
});

test("expectNotCaught は、受けた例外なら、TestFailure", () => {
  $rt.expectNotCaught("a.Busy", Busy, undefined);
  $rt.expectNotCaught("a.Busy", Busy, new Error("other"));
  assert.throws(() => $rt.expectNotCaught("a.Busy", Busy, new Busy()), (e) => e instanceof $rt.TestFailure && e.message === "受けた例外 a.Busy が、そのまま投げられた");
});

test("expectAmong は、undefined か、待った例外なら通り、ほかは TestFailure", () => {
  $rt.expectAmong([["a.Busy", Busy]], undefined);
  $rt.expectAmong([["a.Busy", Busy]], new Busy());
  assert.throws(() => $rt.expectAmong([["a.Busy", Busy]], new Error("x")), (e) => e instanceof $rt.TestFailure && e.message === "失敗しないか、a.Busy を待ったが、Error: x が投げられた");
});
