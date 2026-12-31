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
