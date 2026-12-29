use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
            "生成規則のとおりの並びに、字句と構文の診断はない: 診断は、宣言のない名前 db.table、Base、db.key、shop.Offline と、型の式に書いた例外 Broken、アームと名前だけのメンバーの混ざった union Result だけ",
            || {
                assert_diagnostics(
                    WELL_FORMED,
                    &[
                        at(MISSING, "db.table"),
                        spans(MISSING, 5, 30, 4),
                        at(MISSING, "db.key"),
                        spans(MEMBER, 16, 9, 6),
                        spans(REJECTED, 19, 13, 6),
                        at(MISSING, "shop.Offline"),
                    ],
                );
            },
        );
    t.case("空のファイルに、診断はない", || {
        assert_diagnostics("", &[]);
    });
    t.case("戻り値の型に、void を書ける", || {
        assert_diagnostics(
            "state s: list<int>;\neffect fn e(): void effects s.post;\n",
            &[],
        );
    });
    t.case("戻り値の型に、never を書ける", || {
        assert_diagnostics("exception E;\nfn f(): never throws E;\n", &[]);
    });

    // 期待する位置は、順序を外した字句の範囲。字句が足りない所は、すぐ後ろの字句。本体の要素の並びの違反は、並びを外した
    // 要素の、最初の字句。
    let cases: &[(&str, &str, &'static str)] = &[
            (
                "model: フィールドの名前の後ろは、「:」",
                "model A { first second: int; }",
                "second",
            ),
            ("model: extends の後ろは、名前", "model A extends { }", "{"),
            (
                "model: extends を持つ model に、インデックスは書けない",
                "model A extends B { [key: string]: int; }",
                "[",
            ),
            (
                "union: その場で書く model に、インデックスは書けない",
                "union U { X: { [key: string]: int; }; }",
                "[",
            ),
            (
                "デコレータの適用の名前の、最後でない要素に、予約語は書けない",
                "@a.op.x\nfn f();\n",
                "a.op.x",
            ),
            (
                "model: フィールドの型に、never は書けない",
                "model A { f: never; }",
                "never",
            ),
            (
                "model: フィールドの型に、void は書けない",
                "model A { f: void; }",
                "void",
            ),
            (
                "model: 宣言の名前に、予約語は書けない",
                "model else { }",
                "else",
            ),
            (
                "model: インデックスのキーの名前の後ろは、「:」",
                "model A { [key string]: int; }",
                "string",
            ),
            ("scalar: 名前の後ろは、extends", "scalar S int;", "int"),
            (
                "scalar: ambient を書かなければ、extends は省けない",
                "scalar S;",
                ";",
            ),
            (
                "ambient の scalar: 名前の後ろは、extends か、文の終わり",
                "ambient scalar S: string;",
                ":",
            ),
            (
                "ambient の scalar: extends の後ろは、型",
                "ambient scalar S extends;",
                ";",
            ),
            (
                "ambient の scalar: scalar の後ろは、名前",
                "ambient scalar;",
                ";",
            ),
            (
                "ambient の scalar: export は、ambient の前にだけ書ける",
                "ambient export scalar S;",
                "export",
            ),
            (
                "ambient: export は、ambient の前にだけ書ける",
                "ambient export a: string;",
                "export",
            ),
            (
                "union: 名前の後ろは、「{」",
                "union U extends X { }",
                "extends",
            ),
            (
                "state: 名前の後ろは、「:」",
                "state s list<string>;",
                "list",
            ),
            (
                "state: export は書けない",
                "export state s: string;",
                "export",
            ),
            ("型: list の「<」の後ろは、型", "state s: list<>;", ">"),
            (
                "op: 引数の名前の後ろは、「:」",
                "namespace a {\n  fn f(x string);\n}\n",
                "string",
            ),
            ("op: 節の前は、「:」", "fn f() throws E;", "throws"),
            (
                "read: read の後ろは、fn",
                "read lookup(): M reads rows;",
                "lookup",
            ),
            (
                "effect: 名前の後ろは、引数の並び",
                "effect fn old: effects rows.post;",
                ":",
            ),
            ("bind: 名前の後ろは、to", "bind s other.*;", "other"),
            (
                "effect: 「:」の後ろは、戻り値の型か、throws か、effects",
                "effect fn add(): rows.post;",
                ";",
            ),
            (
                "effect: throws の後ろは、例外の名前",
                "effect fn add(): throws effects rows.post;",
                "effects",
            ),
            (
                "classify: 名前の後ろは、of",
                "classify Stage carts { }",
                "carts",
            ),
            (
                "decorator: 付ける先に、namespace は書けない",
                "decorator bad for namespace;",
                "namespace",
            ),
            (
                "配線: val の後ろは、名前",
                "fn f() {\n  val = g();\n}\n",
                "=",
            ),
            (
                "修飾: 説明のコメントは、デコレータの適用より前",
                "@m.k\n/** d */\nstate s: string;\n",
                "/** d */",
            ),
            (
                "宣言の頭の語でない語から始まる宣言",
                "condition Fresh of M;",
                "condition",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 型のないフィールド",
                "model A { x: ; }",
                ";",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 文の終わりのない、名前空間の最後の宣言",
                "namespace a {\n  state s: int\n}\n",
                "}",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 空の、例外の引数の並び",
                "exception X();",
                ")",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 「:」の後ろに、戻り値も節もない関数の型",
                "fn f():;",
                ";",
            ),
            (
                "並び: インデックスの後ろに、フィールドは書けない",
                "model A {\n  [key: string]: string;\n  x: int;\n}\n",
                "x",
            ),
            (
                "並び: op の本体に、throw の文は書けない",
                "fn g();\nfn f() {\n  g();\n  throw E;\n}\n",
                "throw",
            ),
            (
                "並び: catch のブロックの throw の文は、最後にだけ書ける",
                "fn g();\nfn h();\nfn f() {\n  try {\n    g();\n  } catch (e) {\n    throw e;\n    h();\n  }\n}\n",
                "throw",
            ),
            (
                "名前空間の頭: namespace の後ろは、名前",
                "namespace { }",
                "{",
            ),
            (
                "名前空間の頭: 名前の要素に、予約語は書けない",
                "namespace a.namespace { }",
                "a.namespace",
            ),
            (
                "核の印 @extern: op のほかの宣言の上には、書けない",
                "@extern(\"a\") model M { }",
                "extern",
            ),
            (
                "核の印 @extern: implicit fn の上には、書けない",
                "@extern(\"a\") implicit fn f();",
                "extern",
            ),
            (
                "核の印 @extern: 引数は、一行の文字列",
                "@extern(1) fn f();",
                "1",
            ),
            (
                "核の印 @extern: export の後ろには、書けない",
                "export @extern(\"a\") fn f();",
                "@",
            ),
            (
                "implicit fn: reads の節は、書けない",
                "implicit fn f(): reads s;",
                "reads",
            ),
            (
                "implicit fn: calls の節は、書けない",
                "implicit fn f(): calls g;",
                "calls",
            ),
            (
                "implicit fn: 本体は、書けない",
                "implicit fn f() {\n  g();\n}\n",
                "{",
            ),
            (
                "implicit read fn: reads の節は、書けない",
                "implicit read fn r(): int reads s;",
                "reads",
            ),
            (
                "implicit effect fn: effects の節は、書けない",
                "implicit effect fn e(): effects s.post;",
                "effects",
            ),
            (
                "implicit: 関数とデコレータのほかの宣言には、付けられない",
                "implicit model M { }",
                "implicit",
            ),
            (
                "op: implicit calls の節は、書けない",
                "fn f(): int implicit calls g;",
                "implicit",
            ),
            (
                "decorator fn: calls の節は、書けない",
                "decorator fn d(): calls g;",
                "calls",
            ),
            (
                "decorator: implicit は、for の形には付けられない",
                "implicit decorator x for op, model;",
                "implicit",
            ),
        ];
    for (name, content, token) in cases {
        t.case(name, || assert_diagnostics(content, &[at(SYN, token)]));
    }
}
