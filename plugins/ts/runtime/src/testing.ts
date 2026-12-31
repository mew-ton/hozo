/** 単体テストの枠のケース一つ: 関数 F に渡す引数と、結果を確かめた後に呼ぶ不足アサーション。T は、不足アサーションが受け取る値。 */
export interface Case<F extends (...args: never[]) => unknown, T = Awaited<ReturnType<F>>> {
  readonly args: Parameters<F>;
  readonly check?: (got: T) => void | Promise<void>;
}

/** 単体テストの枠が確かめたことが、成り立たない。仕様の例外ではない。 */
export class TestFailure extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = "TestFailure";
  }
}

/** f が、例外 fqn（クラス want）を投げることを確かめ、投げた値を返す。f が返す Promise が拒否されたときも、投げたことにする。 */
export async function expectThrown<E>(fqn: string, want: abstract new (...args: never[]) => E, f: () => unknown): Promise<E> {
  try {
    await f();
  } catch (error) {
    if (error instanceof want) {
      return error;
    }
    throw new TestFailure(`例外 ${fqn} を待ったが、${String(error)} が投げられた`, { cause: error });
  }
  throw new TestFailure(`例外 ${fqn} を待ったが、投げられなかった`);
}

/** 分類 classify の結果 got が、want のどれかであることを確かめる。 */
export function expectCase<K extends string>(classify: string, want: readonly K[], got: K): void {
  if (!want.includes(got)) {
    throw new TestFailure(`${classify} の ${want.join(" か ")} を待ったが、${got} だった`);
  }
}
