// 期待出力 testdata/tests の単体テストの枠を、Vitest で走らせる: ケースどおりに動く葉と述語を渡し、どのテストも通ることを確かめる。
import * as $auth from "../../internal/tsbase/testdata/tests/expected/gen/auth/types.js";
import * as $rate from "../../internal/tsbase/testdata/tests/expected/gen/rate/types.js";
import type { Leaves } from "../../internal/tsbase/testdata/tests/expected/gen/server/ops.js";
import { runFreshness, runKnown, runLeaves, runSize } from "../../internal/tsbase/testdata/tests/expected/gen/server/tests.js";
import * as $server from "../../internal/tsbase/testdata/tests/expected/gen/server/types.js";

const big: $server.Item = { sku: "big" };
const small: $server.Item = { sku: "small" };
const user: $server.User = { name: "a" };
const ok = $server.Password.of("ok");

const leaves: Leaves = {
  latest: () => big,
  checkPassword: (_, password) => {
    if (password !== ok) throw new $auth.InvalidCredentials();
  },
  newSession: (u) => ({ token: u.name }),
  pick: (n) => {
    if (n === 1) throw new $auth.Busy();
    if (n === 2) throw new $rate.Busy();
    return big;
  },
  fail: (why) => {
    if (why !== "") throw new $server.OK();
  },
  best: (n) => {
    if (n === 1) throw new $auth.Busy();
    if (n === 2) throw new $rate.Busy();
    return big;
  },
  fetch: async (n) => {
    if (n < 0) throw new $auth.Busy();
    return [big];
  },
  priceOf: () => 1,
  total: (calls, items) => items.reduce((sum, item) => sum + calls.priceOf(item), 0),
};

const size: $server.SizeCases = { big: (v) => v.sku === "big", small: (v) => v.sku === "small" };
const freshness: $server.FreshnessCases = { fresh: (v) => v === big, stale: (v) => v !== big };

runLeaves(leaves, {
  latest: { OK: { args: [] } },
  checkPassword: {
    OK: { args: [user, ok] },
    InvalidCredentials: { args: [user, $server.Password.of("ng")] },
  },
  newSession: { OK: { args: [user], check: (got) => { if (got.token !== "a") throw new Error(got.token); } } },
  pick: { OK: { args: [0] }, AuthBusy: { args: [1] }, RateBusy: { args: [2] } },
  fail: { OK: { args: [""] }, ServerOK: { args: ["x"] } },
  best: { OK: { args: [0] }, AuthBusy: { args: [1] }, RateBusy: { args: [2] } },
  fetch: { OK: { args: [1] }, Busy: { args: [-1] } },
  priceOf: { OK: { args: [big] } },
  total: { OK: { args: [{ priceOf: () => 2 }, [big, small]], check: (got) => { if (got !== 4) throw new Error(String(got)); } } },
}, { "server.Freshness": freshness, "server.Size": size });

runSize(size, { Big: big, Small: small });
runKnown({ new: (v) => v === big, kept: (v) => v === small }, { New: big, Kept: small });
runFreshness(freshness, { Fresh: big, Stale: small });
