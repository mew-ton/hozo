// サーバーが受けた request の並びを確かめる。
import { deepStrictEqual } from "node:assert";

export default async function teardown(): Promise<void> {
  deepStrictEqual(await (await fetch("http://127.0.0.1:4318/log")).json(), [
    'POST /posts?draft=true&q=a+b%26c trace=t1 authorization= application/json {"text":"hello"}',
    'PUT /docs?tag=news trace= authorization=Bearer x application/json {"title":"T","tags":["a"]}',
    "GET /ping trace= authorization= undefined ",
    'PATCH /docs/r%201 trace= authorization= application/json {"title":"R"}',
    "DELETE /docs/a%2Fb/2 trace= authorization= undefined ",
    "GET /missing/ping trace= authorization= undefined ",
  ]);
}
