/**
 * 仕様の例外の基底。`name` は例外の FQN、`message` は空の文字列で、`String(e)` は FQN だけになる。
 * 引数は、列挙しないプロパティに置く: Node.js の `util.inspect` が、引数の値（秘密を含みうる）を出さない。
 */
export class Exception extends Error {
  constructor(fqn: string, args: object) {
    super("");
    Object.defineProperty(this, "name", { value: fqn, enumerable: false, configurable: true, writable: true });
    for (const [key, value] of Object.entries(args)) {
      Object.defineProperty(this, key, { value, enumerable: false });
    }
  }
}

/** 人が書く関数の中身が、まだ渡されていない。仕様の例外ではない。 */
export class Unwritten extends Error {
  constructor(fqn: string) {
    super(`${fqn}: まだ中身がない`);
    this.name = "Unwritten";
  }
}

/** 値が、型で決まる分類の、どのケースにも当たらない。仕様の例外ではない。 */
export class ClassificationError extends Error {
  readonly classify: string;

  constructor(classify: string) {
    super(`${classify}: どのケースにも当たらない`);
    this.name = "ClassificationError";
    this.classify = classify;
  }
}
