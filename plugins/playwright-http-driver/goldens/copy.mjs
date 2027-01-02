// 期待出力 testdata/http/expected/gen を、ここの gen に写す: 生成したコードが、ここの node_modules の @playwright/test と
// @hozo/runtime を引けるようにするため。引数 --app を付けると、入力を作る一歩（「未実装」）の中身を、決まった値を返すものに替える。
import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";

rmSync(new URL("gen", import.meta.url), { recursive: true, force: true });
cpSync(new URL("../internal/pwhttp/testdata/http/expected/gen", import.meta.url), new URL("gen", import.meta.url), { recursive: true });
if (process.argv.includes("--app")) {
  const app = new URL("gen/flows/apps/api.ts", import.meta.url);
  const values = {
    "api.makePostInput": '{ draft: true, keyword: "a b&c", trace: "t1", text: "hello", stamp: undefined }',
    "api.makeDocInput": '{ auth: { authorization: "Bearer x" }, filter: { tag: "news" }, doc: { title: "T", tags: ["a"] } }',
    "api.makeRenameInput": '{ id: "r 1", title: "R" }',
    "api.makeRemoveInput": '{ id: "a/b", version: 2 }',
  };
  let text = readFileSync(app, "utf8");
  for (const [op, value] of Object.entries(values)) {
    text = text.replace(`throw new Error("未実装: ${op}");`, `return ${value};`);
  }
  writeFileSync(app, text);
}
