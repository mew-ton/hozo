import { tmpdir } from "node:os";
import { join } from "node:path";
import { defineConfig } from "@playwright/test";

// @e2e.seed の行を入れる SQLite のファイル（runFlows の $seed が、各鎖の前に空にする）。
process.env["HOZO_E2E_SQLITE_SNS"] ??= join(tmpdir(), "hozo-playwright-goldens.db");

// ブラウザの実行ファイルは、環境変数 PLAYWRIGHT_CHROMIUM で替えられる（入れてあるものを使う環境のため）。
const executablePath = process.env["PLAYWRIGHT_CHROMIUM"];

export default defineConfig({
  testDir: "test",
  workers: 1,
  use: executablePath === undefined ? {} : { launchOptions: { executablePath } },
});
