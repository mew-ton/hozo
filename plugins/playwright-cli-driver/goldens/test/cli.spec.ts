// 標準出力を値に読んで返すことと、環境変数のフィールドが CLI に届き、親の値は届かないことと、終了コードが 0 でなければ標準エラーを示して投げること。
import { expect, test } from "@playwright/test";
import { app } from "../gen/flows/apps/tools.js";

const player = { actor: "design.Actor.Author", params: {} };
const step = { expect: [], update() {} };

test("the env field reaches the CLI", async ({ browser }) => {
  const connection = await app.connect(browser, [process.execPath, "cli.mjs"]);
  expect(await app.run("tools.echo", connection, player, step, [{ first: "f", rest: [], title: "t", dryRun: true, token: "tok" }])).toEqual({
    argv: ["--title=t", "--dry-run=true", "--", "f"],
    token: "tok",
  });
  expect(await app.run("tools.echo", connection, player, step, [{ first: "f", rest: [], title: "t", dryRun: true }])).toEqual({
    argv: ["--title=t", "--dry-run=true", "--", "f"],
    token: "",
  });
});

test("an exit code other than 0 throws with stderr", async ({ browser }) => {
  const connection = await app.connect(browser, [process.execPath, "cli.mjs", "fail"]);
  await expect(app.run("tools.touch", connection, player, step, [])).rejects.toThrow(/exited with 3: bad: fail/);
});
