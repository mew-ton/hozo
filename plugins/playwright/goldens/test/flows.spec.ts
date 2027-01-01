// 期待出力 testdata/flows の runFlows に、呼ばれた一歩を記録する Usecases を渡し、呼ぶ順、アクター、params、expect と、update が後の一歩に効くことと、
// @e2e.reset のフローの前にだけ、データベースが @e2e.seed の行だけになることと、@e2e.before の準備が毎回走ることを確かめる。
import { DatabaseSync } from "node:sqlite";
import { expect, test } from "@playwright/test";
import { runFlows, type Usecases } from "../gen/flows/playwright.js";

const log: string[] = [];
const record = (line: string): void => {
  log.push(line);
};

const open = (): DatabaseSync => new DatabaseSync(process.env["HOZO_E2E_SQLITE_SNS"] ?? "", { enableForeignKeyConstraints: true });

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

const usecases: Usecases = {
  async "sns.changePassword"(a, s) {
    record(`changePassword ${a.actor} ${a.params.newPassword ?? ""} ${a.params.password}`);
    s.update("password", a.params.newPassword ?? "");
  },
  async "sns.createPost"(a) {
    record(`createPost ${a.actor}`);
    const db = open();
    try {
      db.prepare('INSERT INTO "posts" ("id", "owner", "body") VALUES (?, ?, ?)').run("p2", "u1", "made");
    } finally {
      db.close();
    }
    return { body: "hi" };
  },
  async "sns.repost"(a, _s, post) {
    record(`repost ${a.actor} ${post.body}`);
  },
  async "sns.signIn"(a) {
    record(`signIn ${a.actor} ${JSON.stringify(a.params)} ${rows()}`);
  },
  async "sns.viewTimeline"(a, s) {
    record(`viewTimeline ${a.actor} ${s.expect.join(",")} ${"password" in a.params ? a.params.password : ""}`);
  },
};

runFlows(usecases);

test.afterAll(() => {
  expect(log).toEqual([
    'signIn design.Actor.Author {"email":"author@example.com","password":"init-pass"} users=u1,u2 posts=seeded',
    "changePassword design.Actor.Author special-pass init-pass",
    "createPost design.Actor.Author",
    'signIn design.Actor.OtherUser {"nickname":"other"} users=u1,u2 posts=seeded,made',
    "viewTimeline design.Actor.OtherUser sns.FeedState.HasPosts ",
    "repost design.Actor.OtherUser hi",
    'signIn design.Actor.Author {"email":"author@example.com","password":"init-pass"} users=u1,u2 posts=seeded',
    "changePassword design.Actor.Author special-pass init-pass",
    "createPost design.Actor.Author",
    'signIn design.Actor.OtherUser {"nickname":"other"} users=u1,u2 posts=seeded,made',
    "viewTimeline design.Actor.OtherUser sns.FeedState.HasPosts ",
    "repost design.Actor.OtherUser hi",
    "signIn design.Actor.Guest {} users=u1,u2 posts=seeded,made",
    "viewTimeline design.Actor.Author sns.FeedState.HasPosts special-pass",
    "signIn design.Actor.Guest {} users=u1,u2 posts=seeded,made",
  ]);
});
