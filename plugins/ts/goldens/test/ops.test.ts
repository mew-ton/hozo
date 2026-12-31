// 期待出力 testdata/ops の op を動かす: create が、葉の op を人が書く関数に、calls の口を状態と別の名前空間の op に、つなぐ。
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $server from "../../internal/tsbase/testdata/ops/expected/gen/server/ops.js";
import * as $serverTypes from "../../internal/tsbase/testdata/ops/expected/gen/server/types.js";
import * as $store from "../../internal/tsbase/testdata/ops/expected/gen/store/ops.js";

const yen = (n: number) => $serverTypes.Yen.of(n);

// server は、呼ばれた口を log に残す依存で作った、名前空間 server の op。
function server(leaves: Partial<$server.Leaves>) {
  const log: string[] = [];
  const unused = (name: string) => () => {
    throw new Error(`${name} は呼ばれないはず`);
  };
  const deps: $server.Deps = {
    leaves,
    orders: { isEmpty: unused("orders.isEmpty"), get: unused("orders.get"), post: (o) => void log.push(`orders.post ${o.total}`), lastOrder: unused("lastOrder"), orderCount: unused("orderCount") },
    draft: { isEmpty: unused("draft.isEmpty"), get: unused("draft.get"), delete: () => void log.push("draft.delete"), dropDraft: unused("dropDraft") },
    count: { get: unused("count.get") },
    users: { isEmpty: unused("users.isEmpty"), get: unused("users.get"), post: async (u) => void log.push(`users.post ${u.name}`), userByName: unused("userByName"), addUser: unused("addUser") },
    "remote.api": { pull: async () => [{ id: "pulled" }], ping: () => "pong", cached: async () => ["c"] },
    store: { save: (row) => void log.push(`store.save ${row.id}`), rows: async () => [{ id: "r" }] },
  };
  return { ops: $server.create(deps), log };
}

test("葉の op: 人が書いた関数に、引数をそのまま渡す。書いていなければ Unwritten", async () => {
  const { ops } = server({ login: (in_, delete_) => ({ name: `${in_.name}:${String(delete_)}` }), me: async () => ({ name: "me" }) });
  expect(ops.login({ name: "a" }, undefined)).toEqual({ name: "a:undefined" });
  await expect(ops.me()).resolves.toEqual({ name: "me" });
  expect(() => ops.checkout({ items: [] })).toThrow($rt.Unwritten);
});

test("calls の op: 渡す口が、同じ名前空間の葉、状態の命令、別の名前空間の op につながる", () => {
  const { ops, log } = server({
    priceOf: (item) => item.price,
    discount: () => yen(1),
    checkout: (calls, cart) => {
      const total = cart.items.reduce((sum, item) => sum + calls.priceOf(item) - calls.discount(item), 0);
      calls.save({ id: "row" });
      calls.ordersPost({ total: yen(total) });
      calls.draftDelete();
      return { total: yen(total) };
    },
  });
  const cart = { items: [{ name: "a", price: yen(10) }, { name: "b", price: yen(5) }] };
  expect(ops.checkout(cart)).toEqual({ total: 13 });
  expect(log).toEqual(["store.save row", "orders.post 13", "draft.delete"]);
});

test("非同期の口: 通信の状態と別の名前空間の op を、await で呼ぶ", async () => {
  let got: unknown[] = [];
  const { ops, log } = server({
    sync: async (calls) => calls.usersPost({ name: "u" }),
    mirror: async (calls) => {
      got = [await calls.pull(), calls.ping(), await calls.cached(), await calls.rows()];
    },
  });
  await ops.sync();
  await ops.mirror();
  expect(log).toEqual(["users.post u"]);
  expect(got).toEqual([[{ id: "pulled" }], "pong", ["c"], [{ id: "r" }]]);
});

test("本体が throw だけの op は、例外を投げる", () => {
  const { ops } = server({});
  expect(() => ops.deny()).toThrow($serverTypes.Unauthorized);
});

test("別の名前空間 store の op も、葉を人が書いた関数につなぐ", async () => {
  const ops = $store.create({ leaves: { rows: async () => [{ id: "x" }] } });
  await expect(ops.rows()).resolves.toEqual([{ id: "x" }]);
  expect(() => ops.unused()).toThrow($rt.Unwritten);
});
