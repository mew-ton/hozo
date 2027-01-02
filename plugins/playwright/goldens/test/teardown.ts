// 生成したテストが行った一歩の並びを確かめる: 呼ぶ順、アクター、params、expect と、update が後の一歩に効くことと、@e2e.reset のフローの前に
// だけ、データベースが @e2e.seed の行だけになることと、@e2e.before の準備が毎回走ること。
import { readFileSync } from "node:fs";
import { deepStrictEqual } from "node:assert";

export default function teardown(): void {
  const log = readFileSync(process.env["HOZO_GOLDENS_LOG"] ?? "", "utf8").split("\n").filter((l) => l !== "");
  deepStrictEqual(log, [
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
}
