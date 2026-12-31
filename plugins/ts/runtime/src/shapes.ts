import { sameLiteral, type Codec, type Literal } from "./codec.js";
import { isObject, unreadable, type Json } from "./tree.js";

type Fields<T> = { readonly [K in keyof T]-?: Codec<T[K]> };

/** model: キーはフィールド名、並びはフィールドの順。省略可能なフィールドは、値がなければ書かず、キーがないことと null を「ない」と読む。 */
export interface ModelCodec<T> extends Codec<T> {
  fields(): { readonly [key: string]: Codec<unknown> };
}

export function model<T>(fqn: string, fields: () => Fields<NoInfer<T>>): ModelCodec<T> {
  let cache: { readonly [key: string]: Codec<unknown> } | undefined;
  const all = () => (cache ??= fields() as { readonly [key: string]: Codec<unknown> });
  return {
    fqn,
    fields: all,
    read(v, path) {
      if (!isObject(v)) {
        throw unreadable(fqn, path, "オブジェクトでない");
      }
      const out: Record<string, unknown> = {};
      for (const [key, codec] of Object.entries(all())) {
        const at = `${path}.${key}`;
        const value = Object.hasOwn(v, key) ? (v[key] as Json) : undefined;
        if (value === undefined || (value === null && codec.optional)) {
          if (!codec.optional) {
            throw unreadable(fqn, at, "キーがない");
          }
          continue;
        }
        out[key] = codec.read(value, at);
      }
      return out as T;
    },
    write(v) {
      const parts: string[] = [];
      const o = v as Record<string, unknown>;
      for (const [key, codec] of Object.entries(all())) {
        if (o[key] === undefined && codec.optional) {
          continue;
        }
        parts.push(JSON.stringify(key) + ":" + codec.write(o[key]));
      }
      return "{" + parts.join(",") + "}";
    },
    zero() {
      const out: Record<string, unknown> = {};
      for (const [key, codec] of Object.entries(all())) {
        if (!codec.optional) {
          out[key] = codec.zero();
        }
      }
      return out as T;
    },
  };
}

/** インデックスの model: キーは、キーの型の文字列。 */
export function index<T>(fqn: string, kv: () => readonly [Codec<keyof NoInfer<T> & string>, Codec<NoInfer<T>[keyof NoInfer<T>]>]): Codec<T> {
  return {
    fqn,
    read(v, path) {
      if (!isObject(v)) {
        throw unreadable(fqn, path, "オブジェクトでない");
      }
      const [key, value] = kv() as unknown as readonly [Codec<string>, Codec<unknown>];
      const out: Record<string, unknown> = {};
      for (const [k, x] of Object.entries(v)) {
        out[key.read(k, `${path}.${k}`)] = value.read(x, `${path}.${k}`);
      }
      return out as T;
    },
    write(v) {
      const [, value] = kv() as unknown as readonly [Codec<string>, Codec<unknown>];
      const o = v as Record<string, unknown>;
      return "{" + Object.keys(o).map((k) => JSON.stringify(k) + ":" + value.write(o[k])).join(",") + "}";
    },
    zero: () => ({}) as T,
  };
}

/** 選択肢がすべてリテラルの型の union。 */
export function literals<T extends Literal>(fqn: string, values: readonly NoInfer<T>[]): Codec<T> {
  return {
    fqn,
    read(v, path) {
      const found = values.find((l) => sameLiteral(v, l));
      if (found === undefined) {
        throw unreadable(fqn, path, "どの選択肢のリテラルとも違う");
      }
      return found;
    },
    write: (v) => JSON.stringify(v),
    zero: () => values[0] as T,
  };
}

function literalChoice<T>(fqn: string, choices: readonly Codec<unknown>[], v: Json, path: string): T {
  for (const c of choices) {
    if (c.literal !== undefined && sameLiteral(v, c.literal)) {
      return c.literal as T;
    }
  }
  throw unreadable(fqn, path, "どのリテラルの型の選択肢とも違う");
}

/** model の選択肢を、印のキー key で見分ける union。選択肢は、model かリテラルの型の定数。 */
export function marked<T>(fqn: string, key: string, choices: () => readonly Codec<NoInfer<T>>[]): Codec<T> {
  const markOf = (c: Codec<unknown>): Literal | undefined => (c as ModelCodec<unknown>).fields?.()[key]?.literal;
  return {
    fqn,
    read(v, path) {
      if (!isObject(v)) {
        return literalChoice(fqn, choices(), v, path);
      }
      const mark = v[key];
      const found = choices().find((c) => c.literal === undefined && mark !== undefined && sameLiteral(mark, markOf(c) as Literal));
      if (found === undefined) {
        throw unreadable(fqn, path, `印 ${key} が、どの選択肢とも違う`);
      }
      return found.read(v, path) as T;
    },
    write(v) {
      if (typeof v !== "object" || v === null) {
        return JSON.stringify(v);
      }
      const mark = (v as Record<string, unknown>)[key];
      const found = choices().find((c) => c.literal === undefined && markOf(c) === mark);
      if (found === undefined) {
        throw unreadable(fqn, "$", `印 ${key} が、どの選択肢とも違う`);
      }
      return found.write(v);
    },
    zero: () => (choices()[0] as Codec<T>).zero(),
  };
}

/** `$rt.union` の読み方: オブジェクトの JSON から、選択肢の名前を決める。決められなければ undefined。 */
export type Reader = (v: { readonly [key: string]: Json }) => string | undefined;

/** 選択肢ごとの固有フィールドのキーが、一つでもある選択肢。ちょうど一つでなければ、決めない。 */
export function byFields(keys: { readonly [choice: string]: readonly string[] }): Reader {
  return (v) => {
    const found = Object.keys(keys).filter((choice) => keys[choice]?.some((k) => Object.hasOwn(v, k)));
    return found.length === 1 ? found[0] : undefined;
  };
}

/** JSON から読めない union: どの JSON も読めない値。 */
export const unreadableUnion: Reader = () => undefined;

/** 選択肢の名前 kind を持つオブジェクトの和の union。 */
export function union<T extends { readonly kind: string }>(fqn: string, choices: () => { readonly [K in NoInfer<T>["kind"]]: Codec<unknown> }, reader: Reader): Codec<T> {
  return {
    fqn,
    read(v, path) {
      const all = choices() as { readonly [kind: string]: Codec<unknown> };
      if (reader === unreadableUnion) {
        throw unreadable(fqn, path, "JSON から読めない union");
      }
      if (!isObject(v)) {
        for (const [kind, c] of Object.entries(all)) {
          if (c.literal !== undefined && sameLiteral(v, c.literal)) {
            return { kind } as T;
          }
        }
        throw unreadable(fqn, path, "どのリテラルの型の選択肢とも違う");
      }
      const kind = reader(v);
      const c = kind === undefined ? undefined : all[kind];
      if (kind === undefined || c === undefined) {
        throw unreadable(fqn, path, "選択肢を決められない");
      }
      return { kind, value: c.read(v, path) } as unknown as T;
    },
    write(v) {
      const c = (choices() as { readonly [kind: string]: Codec<unknown> })[v.kind];
      if (c === undefined) {
        throw unreadable(fqn, "$", `知らない選択肢 ${v.kind}`);
      }
      return c.write((v as unknown as { value?: unknown }).value);
    },
    zero() {
      const [kind, c] = Object.entries(choices() as { readonly [kind: string]: Codec<unknown> })[0] as [string, Codec<unknown>];
      return (c.literal !== undefined ? { kind } : { kind, value: c.zero() }) as unknown as T;
    },
  };
}
