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

/** シームのテストで、中身が呼ばれた回数 got が want であることを確かめる。 */
export function expectCalls(want: number, got: number): void {
  if (got !== want) {
    throw new TestFailure(`中身が ${want} 回呼ばれるのを待ったが、${got} 回だった`);
  }
}

/** f が投げた値（f が返す Promise が拒否されたときは、その理由）。投げなければ undefined。 */
export async function thrownBy(f: () => unknown): Promise<unknown> {
  try {
    await f();
  } catch (error) {
    return error;
  }
  return undefined;
}

/** got が、受けた例外 fqn（クラス caught）でないことを確かめる。 */
export function expectNotCaught(fqn: string, caught: abstract new (...args: never[]) => unknown, got: unknown): void {
  if (got instanceof caught) {
    throw new TestFailure(`受けた例外 ${fqn} が、そのまま投げられた`, { cause: got });
  }
}

/** got が、undefined か、want の例外のどれかであることを確かめる。 */
export function expectAmong(want: readonly (readonly [string, abstract new (...args: never[]) => unknown])[], got: unknown): void {
  if (got !== undefined && !want.some(([, c]) => got instanceof c)) {
    throw new TestFailure(`失敗しないか、${want.map(([fqn]) => fqn).join(" か ")} を待ったが、${String(got)} が投げられた`, { cause: got });
  }
}
