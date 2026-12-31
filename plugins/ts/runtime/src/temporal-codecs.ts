import { readInt64, type Codec } from "./codec.js";
import { isDate, isDateTime, isTime } from "./dates.js";
import { JsonError, unreadable, type Json } from "./tree.js";

function stringCodec<T>(fqn: string, valid: (s: string) => boolean, make: (s: string) => T, text: (v: T) => string, zero: string): Codec<T> {
  return {
    fqn,
    read(v: Json, path: string) {
      if (typeof v !== "string" || !valid(v)) {
        throw unreadable(fqn, path, "形が違う");
      }
      return make(v);
    },
    write: (v) => JSON.stringify(text(v)),
    zero: () => make(zero),
  };
}

const zoned = (s: string) => {
  const offset = s.endsWith("Z") ? "+00:00" : s.slice(-6);
  return globalThis.Temporal.Instant.from(s).toZonedDateTimeISO(offset);
};

const nanos = 1_000_000_000n;

export const datetime = stringCodec("datetime", isDateTime, zoned, (v) => v.toString({ timeZoneName: "never" }), "1970-01-01T00:00:00Z");
export const date = stringCodec("date", isDate, (s) => globalThis.Temporal.PlainDate.from(s), (v) => v.toString(), "1970-01-01");
export const time = stringCodec("time", isTime, (s) => globalThis.Temporal.PlainTime.from(s), (v) => v.toString(), "00:00:00");

export const duration: Codec<globalThis.Temporal.Duration> = {
  fqn: "duration",
  read(v, path) {
    const n = readInt64("duration", v, path);
    return globalThis.Temporal.Duration.from({ seconds: Number(n / nanos), nanoseconds: Number(n % nanos) });
  },
  write(v) {
    if (v.years || v.months || v.weeks || v.days) {
      throw new JsonError(`duration として書けない値（暦の単位を持つ）: ${v.toString()}`);
    }
    const n =
      BigInt(v.hours) * 3600n * nanos +
      BigInt(v.minutes) * 60n * nanos +
      BigInt(v.seconds) * nanos +
      BigInt(v.milliseconds) * 1_000_000n +
      BigInt(v.microseconds) * 1000n +
      BigInt(v.nanoseconds);
    return n.toString();
  },
  zero: () => new globalThis.Temporal.Duration(),
};
