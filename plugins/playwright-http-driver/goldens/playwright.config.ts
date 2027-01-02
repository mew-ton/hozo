import { defineConfig } from "@playwright/test";
import type { Apps } from "./gen/flows/actors.js";

// ブラウザの実行ファイルは、環境変数 PLAYWRIGHT_CHROMIUM で替えられる（入れてあるものを使う環境のため）。
const executablePath = process.env["PLAYWRIGHT_CHROMIUM"];
const base = "http://127.0.0.1:4318/";

// 生成したテスト（gen/flows/flows.spec.ts）と失敗の伝え方のテスト（test/failure.spec.ts）を、小さなサーバー（server.mjs）に走らせ、
// サーバーが受けた request の並びを、終わりに test/teardown.ts が確かめる。
export default defineConfig<{ apps: Partial<Apps> }>({
  testDir: ".",
  testMatch: ["gen/flows/*.spec.ts", "test/*.spec.ts"],
  workers: 1,
  globalTeardown: "./test/teardown.ts",
  webServer: { command: "node server.mjs", url: `${base}log` },
  use: { apps: { api: base }, ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }) },
});
