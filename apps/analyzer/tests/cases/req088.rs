//! `Requirement.ANALYZER_REQ88` のケース。

use super::*;

pub(super) fn analyzer_req88(t: &mut Suite) {
    t.case(
            "`any effect on 状態.操作` の引数: 宛先が、その状態と操作でない効果は DEC_REQ7。位置は、その名前。遷移の効果も。`on` のない `any effect` は、どの効果も受ける。効果でない宣言を指す名前は、DEC_REQ7 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  effect fn drain(): effects t as HasItems -> Empty;\n  decorator fn anyEffect(e: any effect);\n  exception X;\n  @onPut(put) @onPut(post) @onPut(drain) @onPut(e: post) @anyEffect(post) @onPut(X)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ7", "post"), ("DEC_REQ7", "drain"), ("DEC_REQ7", "post")]),
                );
            },
        );
    t.case(
            "`any effect on 状態.操作` の引数: 名前だけの union は、メンバーの効果のどれかが外れれば、その union の名前が DEC_REQ7。`|` でつないだ値は、項ごと。残りの引数は、値ごと",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  union Puts { put; }\n  union Mixed { put; post; }\n  decorator fn posts(...es: any effect on t.post);\n  @onPut(Puts) @onPut(Mixed) @onPut(put | post | Mixed)\n  fn f();\n  @posts(post, put, post)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "Mixed"), ("DEC_REQ7", "post"), ("DEC_REQ7", "Mixed"), ("DEC_REQ7", "put")]),
                );
            },
        );
    t.case(
            "名前だけの union の引数: メンバーでない宣言を指す名前は DEC_REQ7。`|` でつないだ値は、項ごと。名前だけの union を渡せば、そのメンバーで比べる",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union All { Errors; H; }\n  decorator fn onAll(error: All);\n  @onError(E) @onError(G) @onError(E | G | F) @onError(Errors) @onError(All) @onError(M)\n  fn f();\n  @onAll(Errors) @onAll(H) @onAll(G)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "G"), ("DEC_REQ7", "G"), ("DEC_REQ7", "All"), ("DEC_REQ7", "M"), ("DEC_REQ7", "G")]),
                );
            },
        );
    t.case(
            "`|` でつないだ型の引数: どれもが、名前だけの union なら、どれかのメンバーであればよい。名前だけの union でない型が混じれば、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union Two { E; G; }\n  decorator fn either(error: Errors | Two);\n  decorator fn loose(error: Errors | string);\n  @either(F) @either(G) @either(H) @loose(H)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ7", "H")]),
                );
            },
        );
    t.case(
            "`any case of …` の引数: 絞りが、渡したケースの classify に当たらなければ DEC_REQ7。位置は、ケースの名前の全体。絞りのない `any case` は、どのケースも受ける",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  classify Actor of never { Customer; }\n  classify Role of never { Admin; }\n  classify Size of M { Small; Large; }\n  decorator fn anyCase(x: any case);\n  decorator fn subj(x: any case of never);\n  decorator fn typed(x: any case of M);\n  decorator fn named(x: any case of Actor);\n  @anyCase(Size.Small) @subj(Role.Admin) @subj(Size.Small) @typed(Size.Large) @typed(Actor.Customer)\n  fn f();\n  @named(Actor.Customer) @named(Role.Admin)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "Size.Small"), ("DEC_REQ7", "Actor.Customer"), ("DEC_REQ7", "Role.Admin")]),
                );
            },
        );
    t.case(
            "DEC_REQ7 にしない名前: 付けた宣言の引数の名前（同じ名前の宣言があっても。型の誤りは TYPE_REQ4）、宣言を指さない名前、代わりのメンバーを持つ union に触れる名前、代わりを含む型の絞り、`[…]` の中",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union Holed { E; Nope; }\n  classify Size of M { Small; Large; }\n  decorator fn onHoled(error: Holed);\n  decorator fn lost(x: any case of Nope2);\n  decorator fn listed(xs: Errors[]);\n  @onError(g) @onError(nope) @onHoled(G) @onError(Holed) @lost(Size.Small) @listed([G])\n  fn f(g: string);\n  @onError(G)\n  fn h(G: string);\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope2"), ("TYPE_REQ4", "g"), ("TYPE_REQ4", "G")]),
                );
            },
        );
    t.case(
            "名前付きデコレータの宣言の、`=` の後ろの引数も、DEC_REQ7。名前付きデコレータを指す適用に書いた引数と、受ける宣言の引数のない値は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  decorator fixed = onPut(post);\n  decorator again = fixed(post);\n  @fixed(post)\n  @onPut(put, post, nope: post)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ12", "fixed"), ("DEC_REQ11", "post"), ("DEC_REQ11", "post"), ("DEC_REQ11", "nope"), ("DEC_REQ7", "post")]),
                );
            },
        );
    t.case(
            "付け先ごとに重ねた宣言は、付けた要素に当たる宣言の引数で見る。診断の並びは、適用の引数の値の型の診断の後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  model M { id: string; }\n  decorator k(e: any effect on s.put) for model;\n  decorator k(e: any effect on t.post) for read;\n  decorator fn typed(x: int);\n  @k(post) @k(put)\n  model T { }\n  @k(post) @k(put)\n  read fn all(): string[] reads t;\n  @onPut(post) @typed(\"x\")\n  fn f();\n}\n"),
                    marks(&[("TYPE_REQ4", "\"x\""), ("DEC_REQ7", "post"), ("DEC_REQ7", "put"), ("DEC_REQ7", "post")]),
                );
            },
        );
    t.case(
            "`any effect on 状態.操作` の引数: 代わりのメンバーを持つ union と、`on` の状態が、代わりの引数は、DEC_REQ7 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn post(): effects t.post;\n  union Holed { post; Nope; }\n  decorator fn onPut(e: any effect on s.put);\n  decorator fn lostOn(e: any effect on nope.put);\n  @onPut(Holed) @lostOn(post)\n  fn f();\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "nope.put")]),
                );
            },
        );
    t.case("語彙のファイルの適用も、見る", || {
            let found = parse_with(
                &[(PATH, "namespace a {\n  fn f();\n}\n")],
                &[(HTTP, "namespace http {\n  exception E;\n  exception G;\n  union Errors { E; }\n  decorator fn onError(error: Errors);\n  @onError(G)\n  fn g();\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
            assert_eq!(got, [("DEC_REQ7", Some(HTTP))]);
        });
}
