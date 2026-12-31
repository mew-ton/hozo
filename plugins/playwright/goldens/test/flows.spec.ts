// 期待出力 testdata/flows の runFlows に、呼ばれた一歩を記録する Usecases を渡し、呼ぶ順、アクター、params、expect を確かめる。
import { expect, test } from "@playwright/test";
import { runFlows, type Usecases } from "../gen/flows/playwright.js";

const log: string[] = [];
const record = (line: string): void => {
  log.push(line);
};

const usecases: Usecases = {
  async "sns.changePassword"(a) {
    record(`changePassword ${a.actor} ${a.params.newPassword ?? ""} ${a.params.password}`);
  },
  async "sns.createPost"(a) {
    record(`createPost ${a.actor}`);
    return { body: "hi" };
  },
  async "sns.repost"(a, _s, post) {
    record(`repost ${a.actor} ${post.body}`);
  },
  async "sns.signIn"(a) {
    record(`signIn ${a.actor} ${JSON.stringify(a.params)}`);
  },
  async "sns.viewTimeline"(a, s) {
    record(`viewTimeline ${a.actor} ${s.expect.join(",")}`);
  },
};

runFlows(usecases);

test.afterAll(() => {
  expect(log).toEqual([
    'signIn design.Actor.Author {"email":"author@example.com","password":"init-pass"}',
    "changePassword design.Actor.Author special-pass init-pass",
    "createPost design.Actor.Author",
    'signIn design.Actor.OtherUser {"nickname":"other"}',
    "viewTimeline design.Actor.OtherUser sns.FeedState.HasPosts",
    "repost design.Actor.OtherUser hi",
    "viewTimeline design.Actor.Author sns.FeedState.HasPosts",
    "signIn design.Actor.Guest {}",
  ]);
});
