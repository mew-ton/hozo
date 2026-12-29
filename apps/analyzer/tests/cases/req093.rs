//! `Requirement.ANALYZER_REQ93` のケース。

use super::*;

pub(super) fn analyzer_req93(t: &mut Suite) {
    t.case(
            "`decorator fn`: 本体と、包む相手を受ける引数の、どちらかだけを持てば DEC_REQ24。位置は、本体だけなら宣言の名前、引数だけなら、その引数の名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note();\n  decorator fn bodied() {\n    note();\n  }\n  decorator fn bare(next: fn);\n  decorator fn both(next: fn) {\n    next();\n  }\n  decorator fn neither();\n}\n", "DEC_REQ24"),
                    marks(&[("DEC_REQ24", "bodied"), ("DEC_REQ24", "next")]),
                );
            },
        );
    t.case(
            "`decorator fn`: 本体を持ち、包む相手を受ける引数と同じ名前の引数（残りの引数も）を持てば DEC_REQ24。位置は、包む相手を受ける引数の名前",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn twice(next: fn, next: int) {\n    next();\n  }\n  decorator fn rest(go: fn, ...go: string) {\n    go();\n  }\n}\n")
                        .into_iter()
                        .filter(|(code, _)| code == "DEC_REQ24")
                        .collect::<Vec<_>>(),
                    marks(&[("DEC_REQ24", "next"), ("DEC_REQ24", "go")]),
                );
            },
        );
    t.case(
            "`decorator fn`: 本体の道のどれかで、包む相手を、一度も呼ばないか、二度以上呼べば DEC_REQ16。宣言ごとに一つ。位置は、宣言の名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Denied;\n  model T { ok: boolean; }\n  fn ticket(): T;\n  fn label(): string;\n  classify Gate of T { Open; Closed; Held; }\n  fn note();\n  \
                     decorator fn none(next: fn) {\n    note();\n  }\n  \
                     decorator fn many(next: fn) {\n    next();\n    next();\n    next();\n  }\n  \
                     decorator fn half(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => note();\n      Held => throw Denied;\n    }\n  }\n  \
                     decorator fn blocks(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => {\n        note();\n        next();\n      };\n      else => {\n        next();\n        next();\n      };\n    }\n  }\n  \
                     decorator fn valued(next: fn) {\n    val t = ticket();\n    val s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      else => \"none\";\n    };\n    note();\n  }\n  \
                     decorator fn both(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => note();\n      Closed => next();\n      Held => {\n        next();\n        next();\n      };\n    }\n  }\n}\n", "DEC_REQ16"),
                    marks(&[("DEC_REQ16", "none"), ("DEC_REQ16", "many"), ("DEC_REQ16", "half"), ("DEC_REQ16", "blocks"), ("DEC_REQ16", "valued"), ("DEC_REQ16", "both")]),
                );
            },
        );
    t.case(
            "`decorator fn`: 例外を投げて終わる道（`throw` のアームと、`throw` で終わるアームのブロック）は数えず、`try` の文は、`try` のブロックの中で数える。包む相手を受ける引数のない宣言は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Denied;\n  model T { ok: boolean; }\n  fn ticket(): T;\n  fn label(): string;\n  classify Gate of T { Open; Closed; }\n  fn note();\n  \
                     decorator fn guarded(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => throw Denied;\n    }\n  }\n  \
                     decorator fn blocked(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => {\n        note();\n        throw Denied;\n      };\n    }\n  }\n  \
                     decorator fn tried(next: fn) {\n    try {\n      next();\n      note();\n    } catch (e) {\n      note();\n    }\n  }\n  \
                     decorator fn valued(next: fn) {\n    val t = ticket();\n    val s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      Closed => {\n        next();\n        return label();\n      };\n    };\n    note();\n  }\n  \
                     decorator fn assigned(next: fn) {\n    val t = ticket();\n    val s: string;\n    s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      Closed => {\n        next();\n        return label();\n      };\n    };\n    note();\n  }\n  \
                     decorator fn bodied() {\n    note();\n  }\n}\n", "DEC_REQ16"),
                    marks(&[]),
                );
            },
        );
    t.case(
            "`implicit calls` の節: 本体を持つ `decorator fn` と、付け先に op、read、effect、param でないものを持つ `for` の形は DEC_REQ26。位置は、最初の節の `implicit`",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  implicit fn note();\n  implicit fn trace();\n  decorator fn wrapped(next: fn): implicit calls note {\n    next();\n  }\n  decorator fn plain(): implicit calls note;\n  decorator onModel for model: implicit calls note;\n  decorator mixed for op, state: implicit calls note;\n  decorator fine for op, read fn, effect fn, param: implicit calls note;\n  decorator twice for case:\n    implicit calls note\n    implicit calls trace;\n}\n", "DEC_REQ26"),
                    marks(&[("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit")]),
                );
            },
        );
    t.case(
            "`implicit calls` の相手: `implicit read fn` は、付け先が `read fn` だけ、`implicit effect fn` は `effect fn` だけでなければ DEC_REQ27。位置は、書いた名前ごと",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model M { id: string; }\n  implicit read fn pick(): M[];\n  implicit effect fn put(row: M);\n  implicit fn note();\n  decorator fn onOp(): implicit calls pick, note;\n  decorator both for read fn, effect fn: implicit calls pick, put, pick;\n  decorator onRead for read fn: implicit calls pick, put;\n  decorator onEffect for effect fn: implicit calls put;\n}\n", "DEC_REQ27"),
                    marks(&[("DEC_REQ27", "pick"), ("DEC_REQ27", "pick"), ("DEC_REQ27", "put"), ("DEC_REQ27", "pick"), ("DEC_REQ27", "put")]),
                );
            },
        );
    t.case(
            "診断の並び: 説明のコメントのタグ（DOC_REQ1）の診断の後ろ。宣言を書いた順で、一つの宣言の中は、書いた順",
            || {
                let found = marked("namespace a {\n  implicit read fn pick(): string[];\n  fn note();\n  decorator fn early(next: fn): implicit calls pick;\n  decorator fn dup(go: fn, go: int) {\n    note();\n  }\n  /**\n   * @param nope ない\n   */\n  fn f();\n}\n");
                assert_eq!(found, marks(&[("DOC_REQ1", "nope"), ("DEC_REQ24", "next"), ("DEC_REQ27", "pick"), ("DEC_REQ16", "dup"), ("DEC_REQ24", "go")]));
            },
        );
}
