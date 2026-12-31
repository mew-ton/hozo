// 期待出力 testdata/http の httpUsecases を runFlows に渡し、サーバーが受けた request と、応答の読み方と、失敗の伝え方を確かめる。
import { expect, test } from "@playwright/test";
import { runFlows } from "../gen/flows/playwright.js";
import { httpUsecases } from "../gen/flows/playwright-http-driver.js";
import type * as $api from "../gen/api/types.js";

const http = httpUsecases({ api: "http://127.0.0.1:4318/" });
const echoed: $api.Echo[] = [];

runFlows({
  ...http,
  async "api.makePostInput"() {
    return { draft: true, keyword: "a b&c", trace: "t1", text: "hello", stamp: undefined };
  },
  async "api.makeDocInput"() {
    return { auth: { authorization: "Bearer x" }, filter: { tag: "news" }, doc: { title: "T", tags: ["a"] } };
  },
  async "api.makeRenameInput"() {
    return { id: "r 1", title: "R" };
  },
  async "api.makeRemoveInput"() {
    return { id: "a/b", version: 2 };
  },
  async "api.createPost"(actor, step, input) {
    const r = await http["api.createPost"](actor, step, input);
    echoed.push(r);
    return r;
  },
  async "api.saveDoc"(actor, step, input) {
    const r = await http["api.saveDoc"](actor, step, input);
    echoed.push(r);
    return r;
  },
  async "api.remove"(actor, step, input) {
    const r = await http["api.remove"](actor, step, input);
    echoed.push(r);
    return r;
  },
});

test.afterAll(() => {
  expect(echoed).toEqual([
    { method: "POST", url: "/posts?draft=true&q=a+b%26c", trace: "t1", authorization: "", body: 'application/json {"text":"hello"}' },
    { method: "PUT", url: "/docs?tag=news", trace: "", authorization: "Bearer x", body: 'application/json {"title":"T","tags":["a"]}' },
    { method: "DELETE", url: "/docs/a%2Fb/2", trace: "", authorization: "", body: "undefined " },
  ]);
});

test("a status other than 2xx throws with the body", async ({ browser }) => {
  const context = await browser.newContext();
  const failing = httpUsecases({ api: "http://127.0.0.1:4318/missing" });
  await expect(failing["api.ping"]({ actor: "design.Actor.Author", context, page: await context.newPage(), params: {} }, { expect: [], update() {} })).rejects.toThrow(
    'GET /ping returned 500: {"error":"internal"}',
  );
  await context.close();
});
