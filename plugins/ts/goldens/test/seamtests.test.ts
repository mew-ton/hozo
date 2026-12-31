// 期待出力 testdata/seamtests のデコレータのテストの枠を、Vitest で走らせる: 結果どおりに動くシームの実装を渡し、どのテストも通ることを確かめる。
import type { Seams } from "../../internal/tsbase/testdata/seamtests/expected/gen/desk/ops.js";
import { runSeams } from "../../internal/tsbase/testdata/seamtests/expected/gen/desk/tests.js";
import * as $desk from "../../internal/tsbase/testdata/seamtests/expected/gen/desk/types.js";
import * as $trace from "../../internal/tsbase/testdata/seamtests/expected/gen/trace/types.js";

// swallow は、中身を呼び、受ける例外 caught のどれかなら、何もなかったことにする。
function swallow(body: () => void, ...caught: (abstract new (...args: never[]) => unknown)[]): void {
  try {
    body();
  } catch (error) {
    if (!caught.some((c) => error instanceof c)) throw error;
  }
}

// traced は、結果ごとの、デコレータ trace.traced のシーム: Busy は中身を呼ばず、Late は呼んだ後に、Odd は呼ばずに投げる。
function traced(result: "OK" | "Busy" | "Late" | "Odd"): Pick<Seams, "openTraceTraced" | "syncTraceTraced" | "shutTraceTraced"> {
  const around = <R>(body: () => R): R => {
    if (result === "Busy") throw new $trace.Busy();
    if (result === "Odd") throw new $trace.Odd();
    const r = body();
    if (result === "Late") throw new $trace.Late();
    return r;
  };
  return {
    openTraceTraced: (item, body) => around(() => body(item)),
    syncTraceTraced: async (n, body) => {
      if (result === "Busy") throw new $trace.Busy();
      if (result === "Odd") throw new $trace.Odd();
      const r = await body(n);
      if (result === "Late") throw new $trace.Late();
      return r;
    },
    shutTraceTraced: (body) => body(),
  };
}

const others: Omit<Seams, "openTraceTraced" | "syncTraceTraced" | "shutTraceTraced"> = {
  pingTraceQuiet: (body) => swallow(body, $trace.Down),
  fetchTraceSteady: (id, body) => {
    try {
      return body(id);
    } catch (error) {
      if (error instanceof $trace.Down || error instanceof $trace.Cut) return "";
      throw error;
    }
  },
  loadTraceRenamed: (id, body) => {
    try {
      return body(id);
    } catch (error) {
      if (error instanceof $trace.Down) throw new $trace.Late();
      throw error;
    }
  },
  dialTraceStopped: (body) => swallow(body, $trace.Cut),
  idleTraceQuiet: (body) => swallow(body, $trace.Down),
  echoTraceEchoed: (body) => body(),
  hushTraceMuted: (body) => swallow(body, $trace.Down, $desk.Down),
  bothTraceQuiet: (body) => swallow(body, $trace.Down),
  pairTraceRenamed: (body) => {
    try {
      body();
    } catch (error) {
      if (error instanceof $trace.Down) throw new $trace.Late();
      throw error;
    }
  },
  pairTraceStopped: (body) => swallow(body, $trace.Cut),
  bothTraceTwin: (body) => {
    try {
      body();
    } catch (error) {
      if (error instanceof $trace.Cut) throw new $trace.Late();
      throw error;
    }
  },
};

const seams = (result: "OK" | "Busy" | "Late" | "Odd") => () => ({ ...traced(result), ...others });

runSeams({
  "trace.traced": { OK: seams("OK"), Busy: seams("Busy"), Late: seams("Late"), Odd: seams("Odd") },
  "trace.quiet": { OK: seams("OK") },
  "trace.steady": { OK: seams("OK") },
  "trace.renamed": { OK: seams("OK") },
  "trace.stopped": { OK: seams("OK") },
  "trace.echoed": {
    OK: seams("OK"),
    Down: () => ({ ...seams("OK")(), echoTraceEchoed: () => { throw new $trace.Down({ reason: "", message_: "" }); } }),
  },
  "trace.muted": { OK: seams("OK") },
  "trace.twin": { OK: seams("OK") },
});
