//! `Requirement.ANALYZER_REQ95` のケース。

use super::*;

pub(super) fn analyzer_req95(t: &mut Suite) {
    t.case(
            "`bind` が、一つの op の二つ以上の位置（引数、model のフィールドを辿った位置）に当たれば BIND_REQ1。位置は、`bind` の状態の名前で、op ごとに、一つ。位置が、一つか、ない op は、診断にしない",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  model In { token: Token; id: string; }\n  fn two(x: Token, y: Token);\n  fn deep(in: In, extra: Token);\n  fn one(in: In);\n  fn none(id: string);\n}\n"),
                    marks(&[("BIND_REQ1", "token"), ("BIND_REQ1", "token")]),
                );
            },
        );
    t.case(
            "`nullable` の state の `bind` が、省略できない、ただ一つの位置（引数、model のフィールド）に当たれば BIND_REQ2。省略できる位置と、`single` の state は、診断にしない。位置が、二つ以上なら、BIND_REQ1 だけ",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  scalar Token extends string;\n  scalar Key extends string;\n  state token: nullable<Token>;\n  state key: single<Key>;\n  bind token to a.*;\n  bind key to a.*;\n  model In { token: Token; }\n  model Soft { token: Token?; }\n  fn g(t: Token);\n  fn h(in: In);\n  fn soft(t: Token?);\n  fn softer(in: Soft);\n  fn both(x: Token, y: Token?);\n  fn fixed(key: Key);\n}\n"),
                    marks(&[("BIND_REQ2", "token"), ("BIND_REQ2", "token"), ("BIND_REQ1", "token")]),
                );
            },
        );
    t.case(
            "同じ名前空間の、前の `bind` と、同じ op の、同じ位置に当たる `bind` は BIND_REQ5。位置は、後ろの `bind` の状態の名前で、前の `bind` ごとに、一つ。別の名前空間の `bind` とは、比べない",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  export scalar Token extends string;\n  state t1: single<Token>;\n  state t2: single<Token>;\n  state t3: single<Token>;\n  bind t1 to a.*;\n  bind t2 to a.*;\n  bind t3 to a.*;\n  export fn g(t: Token);\n}\nnamespace b {\n  state other: single<a.Token>;\n  bind other to a.*;\n}\n"),
                    marks(&[("BIND_REQ5", "t2"), ("BIND_REQ5", "t3"), ("BIND_REQ5", "t3")]),
                );
            },
        );
    t.case(
            "同じ位置が、いくつあっても、前の `bind` と op の組ごとに、BIND_REQ5 は、一つ。BIND_REQ1 とは、別に出る",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  scalar Token extends string;\n  state t1: single<Token>;\n  state t2: single<Token>;\n  bind t1 to a.*;\n  bind t2 to a.*;\n  fn two(x: Token, y: Token);\n}\n"),
                    marks(&[("BIND_REQ1", "t1"), ("BIND_REQ1", "t2"), ("BIND_REQ5", "t2")]),
                );
            },
        );
    t.case(
            "位置を持たない `bind` は、診断にしない: `list` の state、代わりの state、相手の名前空間でない op、`*` の、下の名前空間の op、別の名前空間の、`export` のない op。`**` は、下の名前空間の op にも当たる。同じ名前の op は、先頭だけを見る",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  export scalar Token extends string;\n  state many: list<Token>;\n  state token: single<Token>;\n  bind many to a.*;\n  bind nope to a.*;\n  bind token to b.*;\n  bind token to c.**;\n  fn local(x: Token, y: Token);\n}\nnamespace b {\n  fn hidden(x: a.Token, y: a.Token);\n  export fn open(x: a.Token, y: a.Token);\n  export fn open(z: a.Token);\n}\nnamespace b.sub {\n  export fn far(x: a.Token, y: a.Token);\n}\nnamespace c.sub {\n  export fn deep(x: a.Token, y: a.Token);\n}\n"),
                    marks(&[("BIND_REQ1", "token"), ("BIND_REQ1", "token")]),
                );
            },
        );
    t.case(
            "診断の並びは、デコレータの宣言の診断の後ろで、`bind` を、書いた順、その中は、op を、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar K1 extends string;\n  scalar K2 extends string;\n  state t1: single<K1>;\n  state t2: single<K2>;\n  bind t1 to a.*;\n  bind t2 to a.*;\n  fn p(x: K2, y: K2);\n  fn q(x: K1, y: K1);\n  fn r(x: K1, y: K1, z: K2, w: K2);\n  fn note();\n  decorator fn bodied() {\n    note();\n  }\n}\n"),
                    marks(&[("DEC_REQ24", "bodied"), ("BIND_REQ1", "t1"), ("BIND_REQ1", "t1"), ("BIND_REQ1", "t2"), ("BIND_REQ1", "t2")]),
                );
            },
        );
}
