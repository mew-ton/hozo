// 期待出力 testdata/web の画面を持つ、小さなサイト。送られた値と開いたページを記録し、/log で返す。
import { createServer } from "node:http";

const log = [];

const page = (body) => `<!doctype html><html><body>${body}</body></html>`;
const pages = {
  "/login": page(`<form aria-label="Sign in" method="post" action="/login">
  <label>Email <input name="email"></label>
  <label>Password <input name="password" type="password"></label>
</form>`),
  "/settings": page(`<div data-testid="settings"><form method="post" action="/settings">
  <label>New password <input name="new-password"></label>
  <button>Save</button>
</form></div>`),
  "/": page(`<h1>Timeline</h1>`),
};

createServer((req, res) => {
  const path = new URL(req.url, "http://localhost").pathname;
  if (path === "/log") {
    res.setHeader("content-type", "application/json");
    res.end(JSON.stringify(log));
    return;
  }
  if (req.method === "POST") {
    let body = "";
    req.on("data", (c) => (body += c));
    req.on("end", () => {
      log.push(`POST ${path} ${body}`);
      res.writeHead(303, { location: "/" }).end();
    });
    return;
  }
  const html = pages[path];
  if (html === undefined) {
    res.writeHead(404).end();
    return;
  }
  log.push(`GET ${path}`);
  res.setHeader("content-type", "text/html");
  res.end(html);
}).listen(4317, "127.0.0.1");
