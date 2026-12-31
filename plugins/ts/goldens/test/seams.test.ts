// 期待出力 testdata/seams の継ぎ目を動かす: シームを持つ op は、人が書くシームに中身を渡して呼び、シームが中身を呼んだときだけ中身が動く。
import { expect, test } from "vitest";
import * as $front from "../../internal/tsbase/testdata/seams/expected/gen/front/ops.js";
import * as $plain from "../../internal/tsbase/testdata/seams/expected/gen/plain/ops.js";
import * as $shop from "../../internal/tsbase/testdata/seams/expected/gen/shop/ops.js";
import * as $types from "../../internal/tsbase/testdata/seams/expected/gen/shop/types.js";

const leaves: Partial<$shop.Leaves> = {
  notify: () => undefined,
  lookup: (id) => ({ id }),
  ping: async () => "pong",
  post: (body, extra) => `${body}+${extra}`,
};

// shop は、シームが通った名前を log に残す依存で作った、名前空間 shop の op。skip のシームは、中身を呼ばない。
function shop(skip = "") {
  const log: string[] = [];
  const around = <A extends unknown[], R>(name: string, args: A, body: (...args: A) => R): R => {
    log.push(name);
    if (name === skip) throw new Error(`${name} で止めた`);
    return body(...args);
  };
  const seams: $shop.Seams = {
    buyTLimited: (id, body) => around("buy.limited", [id], body),
    closedTLimited: (body) => around("closed.limited", [], body),
    notifyTLimited: (item, body) => around("notify.limited", [item], body),
    findTTraced: (id, body) => around("find.traced", [id], body),
    findTLimited: (id, body) => around("find.limited", [id], body),
    pingTTraced: (body) => around("ping.traced", [], body),
    postTLimited: (body, extra, body_) => around("post.limited", [body, extra], body_),
  };
  const ops = $shop.create({ leaves, items: { isEmpty: () => true, get: () => [], addItem: (i) => void log.push(`addItem ${i.id}`) }, seams });
  return { ops, log };
}

test("配線の中で呼んだ、シームを持つ op も外側を通る。二つのシームは、書いた順に入れ子", () => {
  const { ops, log } = shop();
  expect(ops.buy("a")).toEqual({ id: "a" });
  expect(log).toEqual(["buy.limited", "find.traced", "find.limited", "addItem a"]);
});

test("シームが中身を呼ばなければ、中身の効果は動かない", () => {
  const { ops, log } = shop("find.traced");
  expect(() => ops.buy("a")).toThrow("find.traced で止めた");
  expect(log).toEqual(["buy.limited", "find.traced"]);
});

test("葉、never、非同期、引数の名前 body の op も、シームを通って中身を呼ぶ", async () => {
  const { ops, log } = shop();
  expect(() => ops.closed()).toThrow($types.Closed);
  ops.notify({ id: "n" });
  await expect(ops.ping()).resolves.toBe("pong");
  expect(ops.post("b", "e")).toBe("b+e");
  expect(log).toEqual(["closed.limited", "notify.limited", "ping.traced", "post.limited"]);
});

test("シームのアドオンを並べない出力と、別の名前空間から呼ぶ側は、シームを持たない", () => {
  const plain = $plain.create({ leaves, items: { isEmpty: () => true, get: () => [], addItem: () => undefined } });
  expect(plain.buy("p")).toEqual({ id: "p" });
  const front = $front.create({ shop: { buy: (id) => ({ id: `shop ${id}` }) } });
  expect(front.order("x")).toEqual({ id: "shop x" });
});
