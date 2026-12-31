// 期待出力 testdata/callwraps の呼び出しに付けた層を動かす: 呼び出しを、本体のある層が外から順に包む。
import { expect, test } from "vitest";
import * as $shop from "../../internal/tsbase/testdata/callwraps/expected/gen/shop/ops.js";
import * as $shopTypes from "../../internal/tsbase/testdata/callwraps/expected/gen/shop/types.js";

// shop は、呼ばれた口を log に残す依存で作った、名前空間 shop の op。
function shop() {
  const log: string[] = [];
  const ops = $shop.create({
    leaves: {
      mark: (text) => void log.push(`mark ${text}`),
      lookup: (id) => (log.push(`lookup ${id}`), { id }),
      ring: () => void log.push("ring"),
    },
    gate: {
      ping: () => void log.push("ping"),
      log: () => void log.push("log"),
      pulse: async () => void log.push("pulse"),
    },
  });
  return { ops, log };
}

test("層は、書いた順に外から包み、値の引数を渡し、別の名前空間の op と層の本体の呼び出しも包む", () => {
  const { ops, log } = shop();
  expect(ops.find("x")).toEqual({ id: "x" });
  expect(log).toEqual([
    "ring", "lookup x", "mark after", "mark before", "mark t", "ring", "ring", "log", "ping", "mark before", "ring", "ring",
  ]);
});

test("デコレータの本体の呼び出しの層と、返らない呼び出し先", () => {
  const { ops, log } = shop();
  expect(() => ops.stop()).toThrow($shopTypes.Gone);
  expect(log).toEqual(["mark before", "ring", "mark before", "ring", "mark before"]);
});

test("非同期の層の外の層も、呼び出しを書いた op も、非同期になる", async () => {
  const { ops, log } = shop();
  await expect(ops.beat("b")).resolves.toEqual({ id: "b" });
  expect(log).toEqual(["mark before", "pulse", "lookup b"]);
});
