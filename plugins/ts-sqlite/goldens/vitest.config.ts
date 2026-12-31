import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
  resolve: {
    alias: { "@hozo/runtime": fileURLToPath(new URL("../../ts/runtime/src/index.ts", import.meta.url)) },
  },
});
