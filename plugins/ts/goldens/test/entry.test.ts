// 期待出力 testdata/entry の効果の入口を動かす: 効果を呼ぶ前に、引数が言ったケースかを分類で確かめ、違えば CaseError で止めて、状態の口を呼ばない。
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $ops from "../../internal/tsbase/testdata/entry/expected/gen/ops.js";
import type * as $pay from "../../internal/tsbase/testdata/entry/expected/gen/types.js";

// pay は、状態の口を log に残す依存で作った、名前空間 pay の op。支払いの状態は、id が言う。
function pay() {
  const log: string[] = [];
  const ops = $ops.create({
    leaves: { latest: () => ({ id: "held" }), record: async (calls, p) => calls.book(p) },
    payments: {
      isEmpty: () => true,
      get: () => [],
      capture: (p, fee, kind) => void log.push(`capture ${p.id} ${fee} ${kind}`),
      settle: (p) => void log.push(`settle ${p.id}`),
      drop: (p) => void log.push(`drop ${p.id}`),
    },
    ledger: { isEmpty: async () => true, get: async () => [], book: async (p) => void log.push(`book ${p.id}`) },
    "pay.Fresh": { yes: (v) => v.id !== "old", no: (v) => v.id === "old" },
    "pay.Size": { big: (n) => n >= 100, small: (n) => n < 100 },
    "pay.Standing": { pending: (v) => v.id === "pending", held: (v) => v.id === "held", settled: (v) => v.id === "settled" },
  });
  return { ops, log };
}

const caseError = (effect: string, param: string, got: string) =>
  expect.objectContaining({ name: "CaseError", effect, param, got }) as unknown as $rt.CaseError;

test("言ったケースの引数なら、効果を順に呼ぶ。確かめない引数（型で決まる分類）は、そのまま渡す", () => {
  const { ops, log } = pay();
  ops.pay({ id: "held" }, 100, "card");
  expect(log).toEqual(["capture held 100 card", "settle held", "drop held"]);
});

test("言ったケースでない引数は、CaseError で止め、状態の口を呼ばない", () => {
  const pending = pay();
  expect(() => pending.ops.pay({ id: "pending" }, 100, "card")).toThrow(caseError("pay.capture", "payment", "Pending"));
  const small = pay();
  expect(() => small.ops.pay({ id: "held" }, 1, "card")).toThrow(caseError("pay.capture", "fee", "Small"));
  expect([...pending.log, ...small.log]).toEqual([]);
});

test("calls の口を通る効果も確かめ、非同期の状態の口を await で呼ぶ", async () => {
  const fresh = pay();
  await fresh.ops.record({ id: "new" } satisfies $pay.Payment);
  expect(fresh.log).toEqual(["book new"]);
  const old = pay();
  await expect(old.ops.record({ id: "old" })).rejects.toThrow(caseError("pay.book", "payment", "No"));
  expect(old.log).toEqual([]);
});
