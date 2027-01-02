// 期待出力 testdata/flows/expected/gen を、ここの gen に写す: 生成したコードが、ここの node_modules の @playwright/test と
// @hozo/runtime を引けるようにするため。引数 --app を付けると、アプリ sns の一歩の中身を、記録するもの（test/sns.ts）に替える。
import { cpSync, rmSync } from "node:fs";

rmSync(new URL("gen", import.meta.url), { recursive: true, force: true });
cpSync(new URL("../internal/pwgen/testdata/flows/expected/gen", import.meta.url), new URL("gen", import.meta.url), { recursive: true });
if (process.argv.includes("--app")) {
  cpSync(new URL("test/sns.ts", import.meta.url), new URL("gen/flows/apps/sns.ts", import.meta.url));
}
