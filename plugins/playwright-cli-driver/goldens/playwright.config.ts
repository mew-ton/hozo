import { tmpdir } from "node:os";
import { join } from "node:path";
import { defineConfig } from "@playwright/test";
import type { Apps } from "./gen/flows/actors.js";

// ブラウザの実行ファイルは、環境変数 PLAYWRIGHT_CHROMIUM で替えられる（入れてあるものを使う環境のため）。
const executablePath = process.env["PLAYWRIGHT_CHROMIUM"];

// 生成したテスト（gen/flows/flows.spec.ts）と、環境変数と失敗の伝え方のテスト（test/cli.spec.ts）で CLI（cli.mjs）を走らせ、CLI が受けた
// コマンドの並びを、終わりに test/teardown.ts が確かめる。親の TOOLS_TOKEN は、CLI に引き継がれないことを確かめるため。
process.env["HOZO_GOLDENS_LOG"] = join(tmpdir(), "hozo-cli-goldens.log");
process.env["TOOLS_TOKEN"] = "from-parent";

export default defineConfig<{ apps: Partial<Apps> }>({
  testDir: ".",
  testMatch: ["gen/flows/*.spec.ts", "test/*.spec.ts"],
  workers: 1,
  globalSetup: "./test/setup.ts",
  globalTeardown: "./test/teardown.ts",
  use: { apps: { tools: [process.execPath, "cli.mjs"] }, ...(executablePath === undefined ? {} : { launchOptions: { executablePath } }) },
});
