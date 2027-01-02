import { tmpdir } from "node:os";
import { join } from "node:path";
import { defineConfig } from "@playwright/test";
import type { Databases } from "./gen/flows/database.js";

// ブラウザの実行ファイルは、環境変数 PLAYWRIGHT_CHROMIUM で替えられる（入れてあるものを使う環境のため）。
const executablePath = process.env["PLAYWRIGHT_CHROMIUM"];

// 生成したテスト（gen/flows/flows.spec.ts）を走らせ、記録した一歩の並びを、終わりに test/teardown.ts が確かめる。
process.env["HOZO_GOLDENS_LOG"] = join(tmpdir(), "hozo-playwright-goldens.log");
process.env["HOZO_GOLDENS_DB"] = join(tmpdir(), "hozo-playwright-goldens.db");

export default defineConfig<{ databases: Partial<Databases> }>({
  testDir: "gen/flows",
  workers: 1,
  globalSetup: "./test/setup.ts",
  globalTeardown: "./test/teardown.ts",
  use: {
    databases: { sns: process.env["HOZO_GOLDENS_DB"] },
    ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }),
  },
});
