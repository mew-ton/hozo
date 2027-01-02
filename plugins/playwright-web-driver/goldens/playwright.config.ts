import { defineConfig } from "@playwright/test";
import type { Apps } from "./gen/flows/actors.js";

// ブラウザの実行ファイルは、環境変数 PLAYWRIGHT_CHROMIUM で替えられる（入れてあるものを使う環境のため）。
const executablePath = process.env["PLAYWRIGHT_CHROMIUM"];
const baseURL = "http://127.0.0.1:4317";

// 生成したテスト（gen/flows/flows.spec.ts）を、小さなサイト（server.mjs）に走らせ、サイトが受けた操作の並びを、終わりに test/teardown.ts が確かめる。
export default defineConfig<{ apps: Partial<Apps> }>({
  testDir: "gen/flows",
  workers: 1,
  globalTeardown: "./test/teardown.ts",
  webServer: { command: "node server.mjs", url: `${baseURL}/log` },
  use: { apps: { sns: baseURL }, ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }) },
});
