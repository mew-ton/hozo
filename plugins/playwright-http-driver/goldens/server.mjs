// 期待出力の httpUsecases が送る先。POST・PUT・DELETE は、受けたメソッド、パスとクエリ、ヘッダ X-Trace と Authorization、本文を JSON で返し、
// GET /ping と、決まった本文の PATCH /docs/r%201 は 204、ほかは 500。
import { createServer } from "node:http";

createServer((req, res) => {
  let body = "";
  req.on("data", (chunk) => {
    body += chunk;
  });
  req.on("end", () => {
    if (req.method === "GET" && req.url === "/ping") {
      res.writeHead(204).end();
    } else if (req.method === "PATCH" && req.url === "/docs/r%201" && body === '{"title":"R"}') {
      res.writeHead(204).end();
    } else if (["POST", "PUT", "DELETE"].includes(req.method)) {
      const echo = {
        method: req.method,
        url: req.url,
        trace: req.headers["x-trace"] ?? "",
        authorization: req.headers["authorization"] ?? "",
        body: `${req.headers["content-type"]} ${body}`,
      };
      res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify(echo));
    } else {
      res.writeHead(500, { "content-type": "application/json" }).end(JSON.stringify({ error: "internal" }));
    }
  });
}).listen(4318, "127.0.0.1");
