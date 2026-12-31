import assert from "node:assert/strict";
import { test } from "node:test";
import * as $rt from "@hozo/runtime";

const parse = <T>(c: $rt.Codec<T>, text: string) => $rt.json.parse(c, text);
const write = <T>(c: $rt.Codec<T>, v: T) => $rt.json.stringify(c, v);

test("対象がブラウザの日時は、Temporal の型で読み書きする", () => {
  const at = parse($rt.temporal.datetime, '"2026-02-28T23:59:59.5+09:00"');
  assert.equal(at instanceof $rt.Temporal.ZonedDateTime, true);
  assert.equal(at.offset, "+09:00");
  assert.equal(write($rt.temporal.datetime, at), '"2026-02-28T23:59:59.5+09:00"');
  const utc = parse($rt.temporal.datetime, '"2026-01-01T00:00:00Z"');
  assert.equal(utc.timeZoneId, "+00:00");
  assert.equal(write($rt.temporal.datetime, utc), '"2026-01-01T00:00:00+00:00"');
  assert.throws(() => parse($rt.temporal.datetime, '"2026-01-01t00:00:00Z"'), $rt.JsonError);
  assert.equal(write($rt.temporal.date, parse($rt.temporal.date, '"2024-02-29"')), '"2024-02-29"');
  assert.equal(write($rt.temporal.time, parse($rt.temporal.time, '"09:30:00.500"')), '"09:30:00.5"');
  assert.equal(write($rt.temporal.duration, parse($rt.temporal.duration, "90000000001")), "90000000001");
  assert.throws(() => write($rt.temporal.duration, $rt.Temporal.Duration.from({ days: 1 })), $rt.JsonError);
});

test("Temporal の型の零値", () => {
  assert.equal($rt.temporal.datetime.zero().toString({ timeZoneName: "never" }), "1970-01-01T00:00:00+00:00");
  assert.equal($rt.temporal.date.zero().toString(), "1970-01-01");
  assert.equal($rt.temporal.time.zero().toString(), "00:00:00");
  assert.equal($rt.temporal.duration.zero().toString(), "PT0S");
});
