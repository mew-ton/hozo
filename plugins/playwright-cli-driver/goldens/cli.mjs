// 期待出力の cliUsecases が走らせる CLI。echo は、受けた引数と環境変数 TOOLS_TOKEN を JSON で返し、touch は何も出さず、fail は 3 で終わる。
const [command, ...args] = process.argv.slice(2);
if (command === "echo") {
  process.stdout.write(JSON.stringify({ argv: args, token: process.env["TOOLS_TOKEN"] ?? "" }, null, 2));
} else if (command === "touch" && args.length === 0) {
  // 何も出さない
} else {
  process.stderr.write(`bad: ${command}`);
  process.exit(3);
}
