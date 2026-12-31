// 期待出力 testdata/match の match と例外を受ける文を動かす: 値のケースどおりのアームが動き、当たらない値は分類の誤り、受けた例外は分類どおりに扱う。
import * as $rt from "@hozo/runtime";
import { expect, test } from "vitest";
import * as $ops from "../../internal/tsbase/testdata/match/expected/gen/ops.js";
import * as $app from "../../internal/tsbase/testdata/match/expected/gen/types.js";

// app は、葉と状態を log に残す依存で作った、名前空間 app の op。send は、fail が返す例外を投げる。
function app(state: { session?: $app.Session; tier?: $app.Level; fail?: () => Error } = {}) {
  const log: unknown[] = [];
  const ops = $ops.create({
    leaves: {
      refresh: (s) => ({ user: `${s.user}!` }),
      note: (text) => void log.push(text),
      mention: (text) => void log.push(["mention", text]),
      send: () => {
        if (state.fail) throw state.fail();
      },
      load: (id) => {
        if (id === "bad") throw new $app.Refused();
        return `got ${id}`;
      },
      size: () => 9,
      hold: (p) => void log.push(["hold", p]),
    },
    session: { isEmpty: () => state.session === undefined, get: () => state.session },
    tier: { get: () => state.tier ?? "low" },
    label: { get: () => "label" },
    peer: { greet: (s) => void log.push(["greet", s]) },
  });
  return { ops, log };
}

const s = { user: "u" };

test("nullable の分類: 値があるか、ないかでアームが決まる", () => {
  const { ops, log } = app();
  expect(ops.current(s)).toEqual({ user: "u!" });
  expect(() => ops.current(undefined)).toThrow($app.Unauthorized);
  expect(ops.named(s)).toBe("u");
  expect(ops.named(undefined)).toBe("guest");
  expect(log).toEqual(["u", ["mention", "u"], ["mention", undefined]]);
  expect(ops.either(undefined, s)).toBe("some");
  expect(ops.either(undefined, undefined)).toBe("none");
  expect(ops.maybe(undefined)).toBeUndefined();
  expect(ops.fresh(undefined)).toEqual({ user: "guest" });
});

test("list の分類: 並びが空か、でないかで、集める値が決まる", () => {
  const { ops, log } = app();
  expect(ops.firsts(["a", "b"], [])).toEqual(["none", "none"]);
  expect(ops.firsts(["a", "b"], ["y"])).toEqual(["a", "b"]);
  expect(ops.guests(["a"])).toEqual([{ user: "a" }]);
  expect(log).toEqual(["any", "any"]);
});

test("型で決まる分類: 値の形でアームが決まり、ケースのない側は分類の誤り", () => {
  const { ops, log } = app();
  expect(ops.checked(s)).toBe("u");
  expect(() => ops.checked(undefined)).toThrow($rt.ClassificationError);
  ops.flagged(true, "why");
  ops.flagged(undefined, "why");
  expect(ops.graded("low")).toBe("low");
  expect(ops.graded("top")).toBe("rest");
  expect(log).toEqual(["why", "other", "rest"]);
  expect(ops.kinded({ kind: "list", of: "x" })).toBe("x");
  expect(() => ops.kinded("any")).toThrow($rt.ClassificationError);
  expect(ops.shaped({ kind: "core", name: "n" })).toBe("model");
  expect(ops.animal({ kind: "Dog", value: "d" }, "w")).toEqual({ kind: "Dog", value: "d" });
  expect(ops.animal({ kind: "Count", value: 1 }, "w")).toEqual({ kind: "Count", value: 9 });
  expect(() => ops.animal({ kind: "None" }, "w")).toThrow($app.Lost);
  expect(ops.who(s)).toBe("u");
  expect(() => ops.who(undefined)).toThrow($app.Unauthorized);
  expect(ops.answered(false)).toBe("n");
  expect(() => ops.answered(undefined)).toThrow($rt.ClassificationError);
});

test("選択肢の分類: まとめたアームは、選択肢の値をそのまま渡す", () => {
  const { ops, log } = app();
  ops.kept({ kind: "Count", value: 2 });
  ops.kept({ kind: "None" });
  expect(log).toEqual([["hold", { kind: "Count", value: 2 }], "none"]);
});

test("状態の分類: 状態を読んでアームを決め、アームの中では読み直す", () => {
  const { ops, log } = app({ session: s, tier: "high" });
  expect(ops.whoami()).toBe("me");
  expect(ops.tiered()).toBe("upper");
  ops.labeled(undefined);
  expect(log).toEqual(["u", ["mention", "u"], ["greet", s], "u", "t", "upper", "label"]);
  expect(() => app().ops.whoami()).toThrow($app.Unauthorized);
});

test("例外を受ける文: 仕様の例外だけを受け、分類のアームで扱う", () => {
  const lost = () => new $app.Lost({ code: 3, message_: "m" });
  const relay = app({ fail: () => new $app.Refused() });
  expect(() => relay.ops.relay("t")).toThrow($app.Refused);
  expect(relay.log).toEqual(["failed"]);
  const sorted = app({ fail: lost });
  sorted.ops.sorted("t");
  expect(sorted.log).toEqual(["soft"]);
  expect(() => app({ fail: () => new $app.Unauthorized() }).ops.sorted("t")).toThrow($app.Unauthorized);
  const closed = app({ fail: lost });
  closed.ops.closed("t");
  expect(closed.log).toEqual(["m"]);
  expect(() => app({ fail: () => new $app.Unauthorized() }).ops.closed("t")).toThrow($app.Unauthorized);
  const swallowed = app({ fail: () => new $app.Unauthorized() });
  swallowed.ops.swallowed("t");
  expect(swallowed.log).toEqual(["any"]);
  // 仕様の例外でない誤りは、受けない
  expect(() => app({ fail: () => new TypeError("x") }).ops.swallowed("t")).toThrow(TypeError);
});

test("for の中の try: どの回も読んだ値を集め、失敗すれば受けて別の例外を投げる", () => {
  const { ops } = app();
  expect(ops.each(["a", "b"], "w")).toEqual(["got a", "got b"]);
  expect(() => ops.each(["a", "bad"], "w")).toThrow($app.Lost);
});
