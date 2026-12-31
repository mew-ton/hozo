// 期待出力 testdata/cli の cliUsecases を runFlows に渡し、CLI が受けた引数と環境変数と、戻り値の読み方と、失敗の伝え方を確かめる。
import { expect, test } from "@playwright/test";
import * as $rt from "@hozo/runtime";
import { runFlows } from "../gen/flows/playwright.js";
import { cliUsecases } from "../gen/flows/playwright-cli-driver.js";
import * as $tools from "../gen/tools/types.js";

const cli = cliUsecases({ tools: [process.execPath, "cli.mjs"] });
const echoed: $tools.Echo[] = [];
process.env["TOOLS_TOKEN"] = "from-parent";

runFlows({
  ...cli,
  async "tools.makeInput"() {
    return {
      first: "-x",
      rest: ["a b", "--c"],
      title: "t",
      dryRun: false,
      count: 3,
      level: $rt.json.parse($tools.Level, "7"),
      mode: "fast",
    };
  },
  async "tools.echo"(actor, step, input) {
    const r = await cli["tools.echo"](actor, step, input);
    echoed.push(r);
    return r;
  },
});

test.afterAll(() => {
  expect(echoed).toEqual([
    {
      argv: ["--title=t", "--dry-run=false", "--count=3", "--level=7", "--mode=fast", "--", "-x", "a b", "--c"],
      token: "",
    },
  ]);
});

test("an exit code other than 0 throws with stderr", async () => {
  const failing = cliUsecases({ tools: [process.execPath, "cli.mjs", "fail"] });
  await expect(failing["tools.touch"](undefined as never, { expect: [], update() {} })).rejects.toThrow(/exited with 3: bad: fail/);
});

test("the env field reaches the CLI", async () => {
  const r = await cli["tools.echo"](undefined as never, { expect: [], update() {} }, { first: "f", rest: [], title: "t", dryRun: true, token: "tok" });
  expect(r).toEqual({ argv: ["--title=t", "--dry-run=true", "--", "f"], token: "tok" });
});
