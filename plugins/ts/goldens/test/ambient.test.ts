// 期待出力 testdata/ambient を動かす: 配線は、create に渡した ambient の値を引く。ambient の型の定数は、読み書きと零値で投げる。
import { expect, test } from "vitest";
import * as $ops from "../../internal/tsbase/testdata/ambient/expected/gen/app/ops.js";
import * as $look from "../../internal/tsbase/testdata/ambient/expected/gen/look/types.js";

test("配線が ambient の値を引く", () => {
  const log: unknown[] = [];
  const ops = $ops.create({
    leaves: {
      press: (target) => void log.push(["press", target]),
      keep: (n, code) => void log.push(["keep", n, code]),
    },
    ambient: { "app.button": "button", "app.limits": { max: 3 }, "look.greeting": "hello" },
  });
  ops.pressButton();
  ops.keepMax("c");
  expect(ops.greet()).toBe("hello");
  expect(log).toEqual([
    ["press", "button"],
    ["keep", 3, "c"],
  ]);
});

test("ambient の型の定数は、読み書きと零値で投げる", () => {
  expect(() => $look.Element.zero()).toThrow("look.Element は ambient の型");
  expect(() => $look.Semantic.write("x")).toThrow("look.Semantic は ambient の型");
});
