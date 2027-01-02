// 型の検査だけ（tsc）: ユースケースの @prd.usecase.of にないアクターは、does に渡せない。戻り値は、op の戻り値の型。
import type { Fixtures } from "../gen/flows/actors.js";
import { changePassword, createPost } from "../gen/flows/usecases.js";
import type * as $sns from "../gen/sns/types.js";

export async function check({ author, guest }: Pick<Fixtures, "author" | "guest">): Promise<$sns.PostItem> {
  // @ts-expect-error: design.Actor.Guest は sns.changePassword の @prd.usecase.of にない
  await guest.does(changePassword());
  return author.does(createPost());
}
