// 期待出力 testdata/http のアプリが送る先。POST・PUT・DELETE は、受けたメソッド、パスとクエリ、ヘッダ X-Trace と Authorization、本文を JSON で返し、
// GET /ping と、決まった本文の PATCH /docs/r%201 は 204、ほかは 500。受けた request を記録し、GET /log で返す。
import { createServer } from "node:http";

const log = [];

createServer((req, res) => {
  if (req.url === "/log") {
    res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify(log));
    return;
  }
  let body = "";
  req.on("data", (chunk) => {
    body += chunk;
  });
  req.on("end", () => {
    log.push(`${req.method} ${req.url} trace=${req.headers["x-trace"] ?? ""} authorization=${req.headers["authorization"] ?? ""} ${req.headers["content-type"]} ${body}`);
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
