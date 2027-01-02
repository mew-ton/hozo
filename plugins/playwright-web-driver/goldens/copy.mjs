// 期待出力 testdata/web/expected/gen を、ここの gen に写す: 生成したコードが、ここの node_modules の @playwright/test と
// @hozo/runtime を引けるようにするため。引数 --app を付けると、値を返す一歩（「未実装」）の中身を、決まった値を返すものに替える。
import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";

rmSync(new URL("gen", import.meta.url), { recursive: true, force: true });
cpSync(new URL("../internal/pwweb/testdata/web/expected/gen", import.meta.url), new URL("gen", import.meta.url), { recursive: true });
if (process.argv.includes("--app")) {
  const app = new URL("gen/flows/apps/sns.ts", import.meta.url);
  const values = { "sns.audit": '"ok"', "sns.latestPost": '{ body: "hello" }', "sns.latestItem": '{ id: "a b", tab: "x" }' };
  let text = readFileSync(app, "utf8");
  for (const [op, value] of Object.entries(values)) {
    text = text.replace(`throw new Error("未実装: ${op}");`, `return ${value};`);
  }
  writeFileSync(app, text);
}
