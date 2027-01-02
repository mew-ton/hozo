// CLI が受けたコマンドと引数と TOOLS_TOKEN の並びを確かめる。
import { readFileSync } from "node:fs";
import { deepStrictEqual } from "node:assert";

export default function teardown(): void {
  const log = readFileSync(process.env["HOZO_GOLDENS_LOG"] ?? "", "utf8").split("\n").filter((l) => l !== "");
  deepStrictEqual(log, [
    '["echo","--title=t","--dry-run=false","--count=3","--level=7","--mode=fast","--","-x","a b","--c"] token=',
    '["touch"] token=from-parent',
    '["echo","--title=t","--dry-run=true","--","f"] token=tok',
    '["echo","--title=t","--dry-run=true","--","f"] token=',
    '["fail","touch"] token=from-parent',
  ]);
}
