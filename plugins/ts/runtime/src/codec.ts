import { int64Max, int64Min, integerText, JsonError, JsonNumber, sameNumber, unreadable, type Json } from "./tree.js";

/** 型の形を言う定数: その型の値を JSON に書き、JSON から読む。 */
export interface Codec<T> {
  /** 読めない値の誤りの文に出す、型の名前。 */
  readonly fqn: string;
  /** model のフィールドの値がないことを許すか（optional）。 */
  readonly optional?: true;
  /** リテラルの型の値（literal）。 */
  readonly literal?: Literal;
  read(v: Json, path: string): T;
  write(v: T): string;
  /** 型の零値（TS_REQ7）。 */
  zero(): T;
}

export type Literal = string | number | boolean;

/** scalar の定数: `of` で、元の型の値から scalar の値を作る。`of` は値を確かめない。 */
export interface ScalarCodec<S, B> extends Codec<S> {
  of(value: B): S;
}

export const string: Codec<string> = {
  fqn: "string",
  read(v, path) {
    if (typeof v !== "string") {
      throw unreadable("string", path, "文字列でない");
    }
    return v;
  },
  write: (v) => JSON.stringify(v),
  zero: () => "",
};

export const boolean: Codec<boolean> = {
  fqn: "boolean",
  read(v, path) {
    if (typeof v !== "boolean") {
      throw unreadable("boolean", path, "true でも false でもない");
    }
    return v;
  },
  write: (v) => (v ? "true" : "false"),
  zero: () => false,
};

/** 64 ビットの範囲の、整数の形の数を読む（-0 は 0）。 */
export function readInt64(fqn: string, v: Json, path: string): bigint {
  const n = v instanceof JsonNumber ? integerText(v.text) : undefined;
  if (n === undefined) {
    throw unreadable(fqn, path, "整数の形の数でない");
  }
  if (n < int64Min || n > int64Max) {
    throw unreadable(fqn, path, "64 ビットの範囲を超える");
  }
  return n;
}

export const int: Codec<number> = {
  fqn: "int",
  read: (v, path) => Number(readInt64("int", v, path)),
  write(v) {
    if (!Number.isInteger(v)) {
      throw new JsonError(`int として書けない値: ${v}`);
    }
    const n = BigInt(v);
    if (n < int64Min || n > int64Max) {
      throw new JsonError(`int として書けない値（64 ビットの範囲を超える）: ${v}`);
    }
    return n.toString();
  },
  zero: () => 0,
};

export const float: Codec<number> = {
  fqn: "float",
  read(v, path) {
    const n = v instanceof JsonNumber ? Number(v.text) : NaN;
    if (!Number.isFinite(n)) {
      throw unreadable("float", path, v instanceof JsonNumber ? "倍精度の範囲を超える" : "数でない");
    }
    return n;
  },
  write(v) {
    if (!Number.isFinite(v)) {
      throw new JsonError(`float として書けない値: ${v}`);
    }
    return JSON.stringify(v);
  },
  zero: () => 0,
};

/** `unknown`: null でない JSON の値。中の数は、読んだ字のまま持ち、その字を書く。 */
export type Unknown = Exclude<Json, null>;

function writeUnknown(v: Json): string {
  if (v instanceof JsonNumber) {
    return v.text;
  }
  if (Array.isArray(v)) {
    return "[" + (v as readonly Json[]).map(writeUnknown).join(",") + "]";
  }
  if (v !== null && typeof v === "object") {
    const o = v as { readonly [key: string]: Json };
    return "{" + Object.keys(o).map((k) => JSON.stringify(k) + ":" + writeUnknown(o[k] ?? null)).join(",") + "}";
  }
  return JSON.stringify(v);
}

export const unknown: Codec<Unknown> = {
  fqn: "unknown",
  read(v, path) {
    if (v === null) {
      throw unreadable("unknown", path, "null は、unknown の値でない");
    }
    return v;
  },
  write: writeUnknown,
  zero: () => "",
};

/** ambient の型。JSON の形を持たないので、読み書きと零値は投げる。 */
export function ambient<T>(fqn: string): Codec<T> {
  const none = (): never => {
    throw new Error(`${fqn} は ambient の型で、JSON の形を持たない`);
  };
  return { fqn, read: none, write: none, zero: none };
}

/** 省略可能な型 `T?`。値がないことを undefined で持つ。 */
export function optional<T>(of: Codec<T>): Codec<T | undefined> {
  return {
    fqn: of.fqn + "?",
    optional: true,
    read: (v, path) => (v === null ? undefined : of.read(v, path)),
    write: (v) => (v === undefined ? "null" : of.write(v)),
    zero: () => undefined,
  };
}

/** 列の型 `T[]`。null は空の列と読む。 */
export function array<T>(of: Codec<T>): Codec<T[]> {
  return {
    fqn: of.fqn + "[]",
    read(v, path) {
      if (v === null) {
        return [];
      }
      if (!Array.isArray(v)) {
        throw unreadable(of.fqn + "[]", path, "配列でない");
      }
      return (v as readonly Json[]).map((x, i) => of.read(x, `${path}[${i}]`));
    },
    write: (v) => "[" + v.map((x) => of.write(x)).join(",") + "]",
    zero: () => [],
  };
}

export function sameLiteral(v: Json, l: Literal): boolean {
  if (typeof l === "number") {
    return v instanceof JsonNumber && sameNumber(v.text, String(l));
  }
  return v === l;
}

/** リテラルの型。 */
export function literal<const L extends Literal>(value: L): Codec<L> {
  const text = JSON.stringify(value);
  return {
    fqn: text,
    literal: value,
    read(v, path) {
      if (!sameLiteral(v, value)) {
        throw unreadable(text, path, "リテラルと違う");
      }
      return value;
    },
    write: () => text,
    zero: () => value,
  };
}

export function scalar<S extends B, B>(fqn: string, base: Codec<B>): ScalarCodec<S, B> {
  return {
    fqn,
    read: (v, path) => base.read(v, path) as S,
    write: (v) => base.write(v),
    of: (value) => value as S,
    zero: () => base.zero() as S,
  };
}
