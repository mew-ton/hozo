import { readInt64, type Codec } from "./codec.js";
import { JsonError, unreadable, type Json } from "./tree.js";

// RFC 3339 の形（小数部は 0〜9 桁、時刻帯は Z か ±hh:mm。t と z の小文字と、秒の 60 は読まない）。
const dateTimeText = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.(\d{1,9}))?(Z|[+-](\d{2}):(\d{2}))$/;
const dateText = /^(\d{4})-(\d{2})-(\d{2})$/;
const timeText = /^(\d{2}):(\d{2}):(\d{2})(?:\.(\d{1,9}))?$/;

function validDate(y: number, m: number, d: number): boolean {
  const days = [31, y % 4 === 0 && (y % 100 !== 0 || y % 400 === 0) ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
  return m >= 1 && m <= 12 && d >= 1 && d <= (days[m - 1] ?? 0);
}

function validTime(h: number, m: number, s: number): boolean {
  return h <= 23 && m <= 59 && s <= 59;
}

/** 文字列 s が RFC 3339 の日時の形か。 */
export function isDateTime(s: string): boolean {
  const m = dateTimeText.exec(s);
  return (
    m !== null &&
    validDate(Number(m[1]), Number(m[2]), Number(m[3])) &&
    validTime(Number(m[4]), Number(m[5]), Number(m[6])) &&
    (m[8] === "Z" || (Number(m[9]) <= 23 && Number(m[10]) <= 59))
  );
}

export function isDate(s: string): boolean {
  const m = dateText.exec(s);
  return m !== null && validDate(Number(m[1]), Number(m[2]), Number(m[3]));
}

export function isTime(s: string): boolean {
  const m = timeText.exec(s);
  return m !== null && validTime(Number(m[1]), Number(m[2]), Number(m[3]));
}

/** 日時（RFC 3339 の字で持つ）。Temporal を持たない Node.js の LTS でも動く、ランタイムの型。 */
export class DateTime {
  readonly text: string;

  private constructor(text: string) {
    this.text = text;
  }

  /** RFC 3339 の字から作る。形でなければ JsonError。 */
  static parse(text: string): DateTime {
    if (!isDateTime(text)) {
      throw new JsonError(`RFC 3339 の日時でない: ${text}`);
    }
    return new DateTime(text);
  }

  toString(): string {
    return this.text;
  }
}

/** 期間（整数のナノ秒）。 */
export class Duration {
  readonly nanoseconds: bigint;

  constructor(nanoseconds: bigint) {
    this.nanoseconds = nanoseconds;
  }

  toString(): string {
    return `${this.nanoseconds}ns`;
  }
}

/** 日付（`2026-11-21` の字で持つ）。 */
export class Date {
  readonly text: string;

  private constructor(text: string) {
    this.text = text;
  }

  static parse(text: string): Date {
    if (!isDate(text)) {
      throw new JsonError(`日付でない: ${text}`);
    }
    return new Date(text);
  }

  toString(): string {
    return this.text;
  }
}

/** 時刻（秒より細かい部分は、末尾の 0 を除いた字で持つ）。 */
export class Time {
  readonly text: string;

  private constructor(text: string) {
    this.text = text;
  }

  static parse(text: string): Time {
    if (!isTime(text)) {
      throw new JsonError(`時刻でない: ${text}`);
    }
    const [whole, fraction] = text.split(".");
    const digits = (fraction ?? "").replace(/0+$/, "");
    return new Time(digits ? `${whole}.${digits}` : (whole as string));
  }

  toString(): string {
    return this.text;
  }
}

function stringCodec<T>(fqn: string, valid: (s: string) => boolean, make: (s: string) => T, zero: string): Codec<T> {
  return {
    fqn,
    read(v: Json, path: string) {
      if (typeof v !== "string" || !valid(v)) {
        throw unreadable(fqn, path, "形が違う");
      }
      return make(v);
    },
    write: (v) => JSON.stringify(String(v)),
    zero: () => make(zero),
  };
}

export const datetime = stringCodec("datetime", isDateTime, DateTime.parse, "1970-01-01T00:00:00Z");
export const date = stringCodec("date", isDate, Date.parse, "1970-01-01");
export const time = stringCodec("time", isTime, Time.parse, "00:00:00");

export const duration: Codec<Duration> = {
  fqn: "duration",
  read: (v, path) => new Duration(readInt64("duration", v, path)),
  write: (v) => v.nanoseconds.toString(),
  zero: () => new Duration(0n),
};
