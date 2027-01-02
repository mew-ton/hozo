// 期待出力のアプリが走らせる CLI。echo は、受けた引数と環境変数 TOOLS_TOKEN を JSON で返し、touch は何も出さず、fail は 3 で終わる。
// 環境変数 HOZO_GOLDENS_LOG があれば、受けたコマンドと引数と TOOLS_TOKEN を、そのファイルに一行ずつ足す。
import { appendFileSync } from "node:fs";

const [command, ...args] = process.argv.slice(2);
const log = process.env["HOZO_GOLDENS_LOG"];
if (log !== undefined) {
  appendFileSync(log, JSON.stringify([command, ...args]) + ` token=${process.env["TOOLS_TOKEN"] ?? ""}\n`);
}
if (command === "echo") {
  process.stdout.write(JSON.stringify({ argv: args, token: process.env["TOOLS_TOKEN"] ?? "" }, null, 2));
} else if (command === "touch" && args.length === 0) {
  // 何も出さない
} else {
  process.stderr.write(`bad: ${command}`);
  process.exit(3);
}
