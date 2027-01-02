// 記録を空にする。
import { writeFileSync } from "node:fs";

export default function setup(): void {
  writeFileSync(process.env["HOZO_GOLDENS_LOG"] ?? "", "");
}
