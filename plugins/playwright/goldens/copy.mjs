// 期待出力 testdata/flows/expected/gen を、ここの gen に写す: 生成したコードが、ここの node_modules の @playwright/test と
// @hozo/runtime を引けるようにするため。
import { cpSync, rmSync } from "node:fs";

rmSync(new URL("gen", import.meta.url), { recursive: true, force: true });
cpSync(new URL("../internal/pwgen/testdata/flows/expected/gen", import.meta.url), new URL("gen", import.meta.url), { recursive: true });
