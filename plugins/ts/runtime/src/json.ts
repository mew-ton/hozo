import type { Codec } from "./codec.js";
import { parseTree } from "./tree.js";

/** 値 value を、定数 codec の型の JSON にする。書けない値は JsonError。 */
export function stringify<T>(codec: Codec<T>, value: T): string {
  return codec.write(value);
}

/** 文字列 text を、定数 codec の型の値として読む。読めない値は JsonError。 */
export function parse<T>(codec: Codec<T>, text: string): T {
  return codec.read(parseTree(text), "");
}
