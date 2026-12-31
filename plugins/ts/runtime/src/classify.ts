import { ClassificationError, Unwritten } from "./exception.js";

/** 述語で決まる分類の判定: 関数を、並べた順に、すべて呼ぶ。失敗があれば最初の失敗を投げ、真がちょうど一つなら、そのケース。 */
export function classify<K extends string>(fqn: string, cases: readonly (readonly [K, () => boolean])[]): K {
  return decide(fqn, cases.map(([name, f]) => [name, attempt(f)] as const));
}

/** classify の、述語が非同期の形。述語は、一つずつ待つ。 */
export async function classifyAsync<K extends string>(fqn: string, cases: readonly (readonly [K, () => Promise<boolean>])[]): Promise<K> {
  const results: (readonly [K, Result])[] = [];
  for (const [name, f] of cases) {
    try {
      results.push([name, { ok: await f() }]);
    } catch (error) {
      results.push([name, { error }]);
    }
  }
  return decide(fqn, results);
}

/** 人が書く述語が、まだ渡されていない。 */
export function unwritten(fqn: string): never {
  throw new Unwritten(fqn);
}

type Result = { ok: boolean } | { error: unknown };

function attempt(f: () => boolean): Result {
  try {
    return { ok: f() };
  } catch (error) {
    return { error };
  }
}

function decide<K extends string>(fqn: string, results: readonly (readonly [K, Result])[]): K {
  const failed = results.find(([, r]) => "error" in r);
  if (failed !== undefined) {
    throw (failed[1] as { error: unknown }).error;
  }
  const hits = results.filter(([, r]) => "ok" in r && r.ok).map(([name]) => name);
  if (hits.length !== 1) {
    throw new ClassificationError(fqn, hits);
  }
  return hits[0] as K;
}
