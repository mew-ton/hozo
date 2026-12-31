// 期待出力 testdata/wraps の本体のあるデコレータを動かす: op を呼ぶと、デコレータの本体が動き、next() の位置で op の中身を呼ぶ。
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $gateOps from "../../internal/tsbase/testdata/wraps/expected/gen/gate/ops.js";
import * as $gate from "../../internal/tsbase/testdata/wraps/expected/gen/gate/types.js";
import * as $shop from "../../internal/tsbase/testdata/wraps/expected/gen/shop/ops.js";

// shop は、呼ばれた口を log に残す依存で作った、名前空間 shop の op。open が偽なら、門は閉じている。
function shop(open = true, fetchFails = false) {
  const log: unknown[] = [];
  const ops = $shop.create({
    leaves: {
      lookup: (id) => (log.push(`lookup ${id}`), { id }),
      save: (item) => (log.push(`save ${item.id}`), item),
      open: () => void log.push("open"),
      sweep: () => void log.push("sweep"),
      scan: (id) => (log.push(`scan ${id}`), { id }),
      wave: async () => void log.push("wave"),
      fetch: async (id) => {
        log.push(`fetch ${id}`);
        if (fetchFails) throw new $gate.Closed();
        return { id };
      },
    },
    "gate.Gate": { open: (t) => t.ok, shut: (t) => !t.ok },
    gate: {
      ticket: () => (log.push("ticket"), { ok: open }),
      note: (label, times, memo) => void log.push(["note", label, times, memo]),
      pulse: async () => void log.push("pulse"),
    },
    seams: {
      openTraceTraced: (body) => (log.push("traced"), body()),
      closeTraceTraced: (body) => (log.push("traced"), body()),
    },
  });
  return { ops, log };
}

test("next() が match のアーム: 当たれば中身を呼び、当たらなければ中身を呼ばずに投げる", () => {
  const open = shop();
  expect(open.ops.find("a")).toEqual({ id: "a" });
  expect(open.log).toEqual(["ticket", "lookup a"]);
  const shut = shop(false);
  expect(() => shut.ops.find("a")).toThrow($gate.Closed);
  expect(shut.log).toEqual(["ticket"]);
  expect(() => shop().ops.stop()).toThrow($gate.Closed);
});

test("next() の後ろの文は、中身の後に動き、値の引数と渡されていない省略可能な引数を渡す", () => {
  const { ops, log } = shop();
  expect(ops.save({ id: "s" })).toEqual({ id: "s" });
  expect(ops.price("p")).toEqual({ id: "p" });
  expect(ops.scan("c")).toEqual({ id: "c" });
  expect(log).toEqual([
    "save s", ["note", "save", 2, undefined],
    "ticket", "lookup p", ["note", "price", 1, undefined],
    "ticket", ["note", "open", 1, undefined], "scan c",
  ]);
});

test("シームと本体のあるデコレータを重ねると、書いた順に外から包む", () => {
  const { ops, log } = shop();
  ops.open();
  ops.close();
  expect(log).toEqual(["traced", "ticket", "open", ["note", "open", 1, "朝"], "ticket", "traced", "sweep"]);
});

test("非同期の op を呼ぶ本体と、try の中の next()", async () => {
  const ok = shop();
  await ok.ops.wave();
  await expect(ok.ops.fetch("f")).resolves.toEqual({ id: "f" });
  expect(ok.log).toEqual(["pulse", "wave", "fetch f", ["note", "kept", 1, undefined]]);
  const failed = shop(true, true);
  await expect(failed.ops.fetch("f")).rejects.toThrow($gate.Closed);
  expect(failed.log).toEqual(["fetch f", ["note", "failed", 1, undefined]]);
});

test("葉の op に付けたデコレータは、内部の op を呼んでから中身を呼ぶ", () => {
  const log: string[] = [];
  const gate = $gateOps.create({ leaves: { local: () => void log.push("local"), peek: () => (log.push("peek"), { ok: true }) } });
  expect(gate.peek()).toEqual({ ok: true });
  expect(log).toEqual(["local", "peek"]);
  expect(() => $gateOps.create({ leaves: {} }).peek()).toThrow($rt.Unwritten);
});
