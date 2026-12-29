/** JSON の数を、読んだ字のまま持つ値（unknown の中の数の字を変えないため）。 */
export class JsonNumber {
  readonly text: string;

  constructor(text: string) {
    this.text = text;
  }

  toString(): string {
    return this.text;
  }
}

/** 読んだ JSON の値。数は JsonNumber で持つ。 */
export type Json = null | boolean | string | JsonNumber | readonly Json[] | { readonly [key: string]: Json };

/** JSON の値が、型の形でない。書けない値を書こうとしたときも投げる。 */
export class JsonError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "JsonError";
  }
}

export function isObject(v: Json): v is { readonly [key: string]: Json } {
  return v !== null && typeof v === "object" && !Array.isArray(v) && !(v instanceof JsonNumber);
}

export function unreadable(fqn: string, path: string, why: string): JsonError {
  return new JsonError(`${fqn} として読めない値（${path || "$"}）: ${why}`);
}

/** 文字列 text を、数を JsonNumber にした木として読む。 */
export function parseTree(text: string): Json {
  try {
    return JSON.parse(text, (_key, value: unknown, context?: { source?: string }) =>
      typeof value === "number" ? new JsonNumber(context?.source ?? String(value)) : value,
    ) as Json;
  } catch (e) {
    throw new JsonError(`JSON として読めない: ${(e as Error).message}`);
  }
}

/** JSON の数の字を、符号、末尾の 0 を除いた桁、10 の指数に分けたもの。0 は digits が 0n。 */
interface Decimal {
  negative: boolean;
  digits: bigint;
  exponent: bigint;
}

const numberText = /^(-?)(\d+)(?:\.(\d+))?(?:[eE]([+-]?\d+))?$/;

function decimal(text: string): Decimal | undefined {
  const m = numberText.exec(text);
  if (!m) {
    return undefined;
  }
  const fraction = m[3] ?? "";
  let digits = BigInt((m[2] ?? "0") + fraction);
  let exponent = BigInt(m[4] ?? "0") - BigInt(fraction.length);
  if (digits === 0n) {
    return { negative: false, digits: 0n, exponent: 0n };
  }
  while (digits % 10n === 0n) {
    digits /= 10n;
    exponent += 1n;
  }
  return { negative: m[1] === "-", digits, exponent };
}

/** 二つの数の字が、同じ数か（丸めずに比べる）。 */
export function sameNumber(a: string, b: string): boolean {
  const x = decimal(a);
  const y = decimal(b);
  return x !== undefined && y !== undefined && x.negative === y.negative && x.digits === y.digits && x.exponent === y.exponent;
}

/** 整数の形の字（小数点も指数も持たない）なら、その値。 */
export function integerText(text: string): bigint | undefined {
  return /^-?(0|[1-9]\d*)$/.test(text) ? BigInt(text) : undefined;
}

export const int64Min = -(2n ** 63n);
export const int64Max = 2n ** 63n - 1n;
