// 期待出力 testdata/web の webUsecases を runFlows に渡し、サイトが受けた操作の並びを確かめる。
import { expect, test } from "@playwright/test";
import { runFlows } from "../gen/flows/playwright.js";
import { webUsecases } from "../gen/flows/playwright-web-driver.js";

runFlows({
  ...webUsecases,
  async "sns.audit"() {
    return "ok";
  },
  async "sns.latestPost"() {
    return { body: "hello" };
  },
  async "sns.latestItem"() {
    return { id: "a b", tab: "x" };
  },
});

test.afterAll(async ({ request }) => {
  expect(await (await request.get("/log")).json()).toEqual([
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
});
