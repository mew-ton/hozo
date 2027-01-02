// サイトが受けた操作の並びを確かめる。
import { deepStrictEqual } from "node:assert";

export default async function teardown(): Promise<void> {
  deepStrictEqual(await (await fetch("http://127.0.0.1:4317/log")).json(), [
    "GET /login",
    "POST /login email=author%40example.com&password=init-pass",
    "GET /",
    "GET /settings",
    "POST /settings new-password=special-pass",
    "GET /",
    "GET /",
    "POST /repost/2 ",
    "GET /",
    "GET /item/a%20b?tab=x",
    "GET /login",
    "POST /login email=author%40example.com&password=special-pass",
    "GET /",
  ]);
}
