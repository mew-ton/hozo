import { defineConfig } from "@playwright/test";

// ブラウザの実行ファイルは、環境変数 PLAYWRIGHT_CHROMIUM で替えられる（入れてあるものを使う環境のため）。
const executablePath = process.env["PLAYWRIGHT_CHROMIUM"];
const baseURL = "http://127.0.0.1:4317";

export default defineConfig({
  testDir: "test",
  workers: 1,
  webServer: { command: "node server.mjs", url: `${baseURL}/log` },
  use: { baseURL, ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }) },
});
