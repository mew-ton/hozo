// アプリ sns の、一歩の中身を記録するもの（copy.mjs --app が、生成した gen/flows/apps/sns.ts と替える）。
import { appendFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { defineApp } from "../define.js";
import type * as $sns from "../../sns/types.js";

export type Target = undefined;

export type Connection = undefined;

const record = (line: string): void => {
  appendFileSync(process.env["HOZO_GOLDENS_LOG"] ?? "", line + "\n");
};

const open = (): DatabaseSync => new DatabaseSync(process.env["HOZO_GOLDENS_DB"] ?? "", { enableForeignKeyConstraints: true });

const rows = (): string => {
  const db = open();
  try {
    const users = db.prepare('SELECT "id" FROM "users" ORDER BY "id"').all().map((r) => r["id"]);
    const posts = db.prepare('SELECT "body" FROM "posts" ORDER BY "id"').all().map((r) => r["body"]);
    return `users=${users.join(",")} posts=${posts.join(",")}`;
  } finally {
    db.close();
  }
};

type Params = { readonly password?: string; readonly newPassword?: string };

export const app = defineApp<Target, Connection>({
  name: "sns",
  connects: false,
  async connect() {
    return undefined;
  },
  async close() {},
  usecases: {
    async "sns.changePassword"(_c, a, s) {
      const p = a.params as Params;
      record(`changePassword ${a.actor} ${p.newPassword ?? ""} ${p.password ?? ""}`);
      s.update("password", p.newPassword ?? "");
    },
    async "sns.createPost"(_c, a) {
      record(`createPost ${a.actor}`);
      const db = open();
      try {
        db.prepare('INSERT INTO "posts" ("id", "owner", "body") VALUES (?, ?, ?)').run("p2", "u1", "made");
      } finally {
        db.close();
      }
      return { body: "hi" } satisfies $sns.PostItem;
    },
    async "sns.repost"(_c, a, _s, post: $sns.PostItem) {
      record(`repost ${a.actor} ${post.body}`);
    },
    async "sns.signIn"(_c, a) {
      record(`signIn ${a.actor} ${JSON.stringify(a.params)} ${rows()}`);
    },
    async "sns.viewTimeline"(_c, a, s) {
      record(`viewTimeline ${a.actor} ${s.expect.join(",")} ${(a.params as Params).password ?? ""}`);
    },
  },
});
