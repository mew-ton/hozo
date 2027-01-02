// 期待出力 testdata/cli/expected/gen を、ここの gen に写す: 生成したコードが、ここの node_modules の @playwright/test と
// @hozo/runtime を引けるようにするため。引数 --app を付けると、入力を作る一歩（「未実装」）の中身を、決まった値を返すものに替える。
import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";

rmSync(new URL("gen", import.meta.url), { recursive: true, force: true });
cpSync(new URL("../internal/pwcli/testdata/cli/expected/gen", import.meta.url), new URL("gen", import.meta.url), { recursive: true });
if (process.argv.includes("--app")) {
  const app = new URL("gen/flows/apps/tools.ts", import.meta.url);
  const input = '{ first: "-x", rest: ["a b", "--c"], title: "t", dryRun: false, count: 3, level: $rt.json.parse($tools.Level, "7"), mode: "fast" }';
  const text = readFileSync(app, "utf8").replace('throw new Error("未実装: tools.makeInput");', `return ${input};`);
  writeFileSync(app, text);
}
