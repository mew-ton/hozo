// ステータスが 2xx でない応答は、メソッドとパスとステータスと本文を示して投げる。
import { expect, test } from "@playwright/test";
import { app } from "../gen/flows/apps/api.js";

test("a status other than 2xx throws with the body", async ({ browser }) => {
  const connection = await app.connect(browser, "http://127.0.0.1:4318/missing");
  await expect(app.run("api.ping", connection, { actor: "design.Actor.Author", params: {} }, { expect: [], update() {} }, [])).rejects.toThrow(
    'GET /ping returned 500: {"error":"internal"}',
  );
  await app.close(connection);
});
