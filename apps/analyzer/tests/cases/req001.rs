//! `Requirement.ANALYZER_REQ1` のケース。

use super::*;

pub(super) fn analyzer_req1(t: &mut Suite) {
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
                "ambient: 値の宣言に、export は書けない",
                "export ambient a: string;",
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

    t.case(
        "核の印 @extern: 同じ op に、二度は書けない",
        || {
            assert_diagnostics(
                "@extern(\"a\")\n@extern(\"b\") fn f();\n",
                &[spans(SYN, 2, 2, 6)],
            );
        },
    );
    t.case("model: override の型に、void は書けない", || {
        assert_diagnostics(
            "model B extends A { override f: void; }",
            &[spans(MISSING, 1, 17, 1), at(SYN, "void")],
        );
    });
    t.case(
        "model: override の名前の後ろは、「:」か、文の終わり",
        || {
            assert_diagnostics(
                "model B extends A { override first second; }",
                &[spans(MISSING, 1, 17, 1), at(SYN, "second")],
            );
        },
    );
    t.case("並び: else のアームの後ろに、アームは書けない", || {
            assert_diagnostics("fn f(m: M) {\n  match (m by K) {\n    A => g();\n    else => none;\n    B => h();\n  };\n}\n", &[spans(MISSING, 1, 9, 1), spans(MISSING, 2, 15, 1), spans(MISSING, 3, 10, 1), at(SYN, "B")]);
        });
    t.case(
        "並び: else のアームだけの match は書けない",
        || {
            assert_diagnostics(
                "fn f(m: M) {\n  match (m by K) {\n    else => g();\n  };\n}\n",
                &[
                    spans(MISSING, 1, 9, 1),
                    spans(MISSING, 2, 15, 1),
                    at(SYN, "else"),
                ],
            );
        },
    );
    t.case("classify: ケースの型の後ろは、as", || {
        assert_diagnostics(
            "classify K of M {\n  Found: find Other;\n}\n",
            &[spans(MISSING, 1, 15, 1), at(SYN, "Other")],
        );
    });
    t.case(
        "classify: ケースの名前に、予約語は書けない",
        || {
            assert_diagnostics(
                "classify K of M {\n  A;\n  default;\n}\n",
                &[spans(MISSING, 1, 15, 1), at(SYN, "default")],
            );
        },
    );
    t.case("列は、コードポイントで数える", || {
        let got = parse_files(&[(PATH, "/** 説明 */ model else { }")]);
        assert_eq!(got.len(), 1, "diagnostics: {got:#?}");
        assert_eq!(
            got[0].range,
            Some(Range {
                start: Position { line: 1, col: 17 },
                end: Position { line: 1, col: 21 },
            })
        );
    });
    t.case("並び: disjoint のアームは、二つ以上", || {
        assert_diagnostics(
            "fn f() {\n  disjoint {\n    g();\n  }\n}\n",
            &[spans(SYN, 4, 3, 1)],
        );
    });
    t.case(
        "字句が足りない所の後ろに、字句がなければ、ファイルの終わり",
        || {
            assert_diagnostics("state s: int", &[at_end(SYN)]);
        },
    );
    t.case(
        "ファイルの終わりは、最後の字句の後ろの、改行とコメントの後ろ",
        || {
            assert_diagnostics("state s: int\n\n// comment\n", &[spans(SYN, 4, 1, 0)]);
        },
    );
    t.case(
        "対の「}」のない名前空間の診断は、ファイルの終わり",
        || {
            assert_diagnostics("namespace a {\n  model M { }\n\n", &[spans(SYN, 4, 1, 0)]);
        },
    );
    t.case(
        "戻り値の型の「??」の後ろの「{」は、本体の始まり",
        || {
            assert_diagnostics(
                "fn f(): M?? {\n  g();\n}\n",
                &[spans(MISSING, 1, 9, 1), spans(MISSING, 2, 3, 1)],
            );
        },
    );
    t.case("op の戻り値の型に、void を書ける", || {
        assert_diagnostics("fn f(): void;\n", &[]);
    });
    t.case(
        "デコレータの適用の名前の、最後の要素は、予約語でよい",
        || {
            assert_diagnostics("@fn\nfn f();\n", &[spans(MISSING, 1, 2, 2)]);
            assert_diagnostics("@effects\nfn f();\n", &[spans(MISSING, 1, 2, 7)]);
        },
    );
    t.case(
        "デコレータの適用の引数に、true と false を書ける",
        || {
            assert_diagnostics("@m.k(true, false)\nfn f();\n", &[spans(MISSING, 1, 2, 3)]);
        },
    );
    t.case(
        "修飾したデコレータの適用の名前の、最後の要素は、予約語でよい: 名前全体が、一つの名前",
        || {
            assert_diagnostics("@x.http.default\nfn f();\n", &[spans(MISSING, 1, 2, 14)]);
            assert_diagnostics("@http.default\nfn f();\n", &[spans(MISSING, 1, 2, 12)]);
        },
    );
    t.case(
        "for の形のデコレータの宣言の、付ける先に、op と、ほかの先",
        || {
            assert_diagnostics("decorator m for op, model;\n", &[]);
        },
    );
    t.case(
        "前に export のある名前空間は、頭の違反",
        || {
            assert_diagnostics(
                "export namespace c {\n  model M { first second: int; }\n}\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    for content in [
        "decorator m for op;\n",
        "decorator m(x: int) for op;\n",
        "decorator m;\n",
    ] {
        t.case(content.trim_end(), || {
            assert_diagnostics(content, &[on_line(SYN, 1)]);
        });
    }
    t.case(
        "catch のブロックの、最後の throw の文に、診断はない",
        || {
            assert_diagnostics(
                "fn f() {\n  try {\n    g();\n  } catch (e) {\n    h();\n    throw e;\n  }\n}\n",
                &[spans(MISSING, 3, 5, 1), spans(MISSING, 5, 5, 1)],
            );
        },
    );

    // 説明のコメントの中の、タグの違反（`plugins/language/spec/grammar.hozo`「ドキュメンテーションコメント」）。位置は、そのタグ。
    let tags: &[(&str, &str, &'static str)] = &[
        (
            "タグ: 文章のないデコレータのタグ",
            "/**\n * 説明\n * @note.mark\n */\nmodel M { id: string; }\n",
            "@note.mark",
        ),
        (
            "タグ: 名前が修飾された @param",
            "/**\n * @param a.b 説明\n */\nfn f(x: int);\n",
            "@param",
        ),
        (
            "タグ: 名前空間の説明のコメントに、デコレータのタグは書けない",
            "/**\n * 説明\n * @note.context 文章\n */\nnamespace a {\n}\n",
            "@note.context",
        ),
    ];
    for (name, content, tag) in tags {
        t.case(name, || assert_diagnostics(content, &[starts(SYN, tag)]));
    }
    t.case(
        "タグ: union のアームの説明のコメントに、デコレータのタグは書けない",
        || {
            assert_diagnostics(
                "union U {\n  /**\n   * アーム\n   * @note.context 文章\n   */\n  X: M;\n}\n",
                &[starts(SYN, "@note.context"), spans(MISSING, 6, 6, 1)],
            );
        },
    );
    t.case(
        "タグ: union のアームの説明のコメントに、文章のないデコレータのタグは書けない",
        || {
            assert_diagnostics(
                "union U {\n  /**\n   * アーム\n   * @note.mark\n   */\n  X: M;\n}\n",
                &[starts(SYN, "@note.mark"), spans(MISSING, 6, 6, 1)],
            );
        },
    );
    t.case(
        "タグ: 宣言の説明のコメントの、文章のあるデコレータのタグに、字句と構文の診断はない",
        || {
            assert_diagnostics(
                "/**\n * 説明\n * @note.context 文章\n */\nmodel M { id: string; }\n",
                &[spans(MISSING, 3, 5, 12)],
            );
        },
    );
    t.case(
        "診断のファイルは、誤りのあるファイル",
        || {
            let got = parse_files(&[
                ("spec/a.hozo", "scalar S int;"),
                ("spec/ok.hozo", "scalar T extends int;"),
                ("spec/b.hozo", "state s list<string>;"),
            ]);
            let got = sorted(got);
            let files: Vec<Option<&str>> = got.iter().map(|d| d.file.as_deref()).collect();
            assert_eq!(files, vec![Some("spec/a.hozo"), Some("spec/b.hozo")]);
        },
    );
    let more: &[(&str, &str, &'static str)] = &[
        (
            "型: on の後ろのケースの名前の要素に、予約語は書けない",
            "state s: Order on Stage.model;",
            "Stage.model",
        ),
        (
            "デコレータの適用の引数に、true と false のほかの予約語は書けない",
            "@m.k(model)\nfn f();\n",
            "model",
        ),
        (
            "型: 頭が予約語の名前は、「.」で続けない",
            "state s: model.x;",
            "model",
        ),
        (
            "型: 要素に予約語のある名前は、型の名前にならない",
            "state s: res.op;",
            "res.op",
        ),
        ("型: on の後ろは、ケースの名前", "state s: Order on;", ";"),
        (
            "型: 絞り込みの「|」の後ろは、ケースの名前",
            "state s: Order on Stage.Accepted |;",
            ";",
        ),
        (
            "デコレータの適用: @ の後ろは、名前",
            "@(1)\nmodel M { id: string; }\n",
            "(",
        ),
        (
            "op: throws の後ろは、例外の名前: 本体の「{」",
            "fn f(): User throws {\n  g();\n}\n",
            "{",
        ),
        (
            "effect: 状態.操作 の後ろに、字句は続かない",
            "effect fn add(): effects users.post extra;",
            "extra",
        ),
        (
            "effect: 戻り値の型の後ろは、throws か effects",
            "effect fn add(): User users.post;",
            "users.post",
        ),
        (
            "effect: effects の後ろは、状態.操作 か、遷移",
            "effect fn add(): effects;",
            ";",
        ),
        (
            "effect: 遷移の、as の後ろのケースの後ろは、->",
            "effect fn move(): effects Checkout as Shopping;",
            ";",
        ),
        (
            "effect: 遷移の、-> の後ろは、ケースの名前か、any",
            "effect fn move(): effects Checkout as Shopping -> ;",
            ";",
        ),
        ("classify: of の後ろは、型", "classify K of { }", "{"),
        ("classify: 対象の後ろは、「{」", "classify K of carts;", ";"),
        (
            "classify: of の後ろの any の後ろは、exception",
            "classify K of any { }",
            "{",
        ),
        (
            "classify: 対象の「,」の後ろは、型",
            "classify K of carts, { }",
            "{",
        ),
        (
            "並び: フィールドの後ろに、インデックスは書けない",
            "model A {\n  x: int;\n  [key: string]: string;\n}\n",
            "[",
        ),
        (
            "並び: フィールドの後ろの、修飾を持つインデックスの診断は、修飾の最初の字句",
            "model A {\n  x: int;\n  /** d */ [key: string]: string;\n}\n",
            "/** d */",
        ),
        (
            "並び: extends を持つ model の、修飾を持つインデックスの診断は、修飾の最初の字句",
            "model A extends B {\n  /** d */ [key: string]: string;\n}\n",
            "/** d */",
        ),
    ];
    for (name, content, token) in more {
        t.case(name, || assert_diagnostics(content, &[at(SYN, token)]));
    }
    t.case(
        "並び: 二つ目のインデックスは、書けない",
        || {
            assert_diagnostics(
                "model A {\n  [a: string]: int;\n  [b: string]: int;\n}\n",
                &[spans(SYN, 3, 3, 1)],
            );
        },
    );
    // ケースの名前の後ろの型付け。分類の対象の M は、宣言がないので、RES_REQ1 も出る。
    let typings: &[(&str, &str, Want)] = &[
        (
            "classify: ケースの型付けの前は、「:」",
            "classify K of M {\n  A find as M;\n}\n",
            at(SYN, "find"),
        ),
        (
            "classify: 「:」の後ろは、型",
            "classify K of M {\n  A: ;\n}\n",
            at(SYN, ";"),
        ),
        (
            "classify: as の後ろは、型",
            "classify K of M {\n  A: find as;\n}\n",
            at(SYN, ";"),
        ),
        (
            "classify: 型付けの any の後ろは、exception",
            "classify K of M {\n  A: any as M;\n}\n",
            spans(SYN, 2, 10, 2),
        ),
        (
            "classify: 型付けの「,」の後ろは、型",
            "classify K of M {\n  A: find as M,;\n}\n",
            at(SYN, ";"),
        ),
    ];
    for (name, content, want) in typings {
        t.case(name, || {
            assert_diagnostics(content, &[spans(MISSING, 1, 15, 1), *want]);
        });
    }
    t.case(
        "decorator: for の形の、付ける先の後ろに、implicit calls のほかの節は書けない",
        || {
            assert_diagnostics("decorator m for model: throws E;\n", &[at(SYN, "throws")]);
        },
    );
    t.case(
        "decorator: for の形の、付ける先の後ろに、本体は書けない",
        || {
            assert_diagnostics("decorator m for model {\n  g();\n}\n", &[at(SYN, "{")]);
        },
    );
    t.case(
        "引数の並びの頭が「(」でなければ、その字句",
        || {
            assert_diagnostics("fn f a();\n", &[spans(SYN, 1, 6, 1)]);
            assert_trees("fn f a();\n", &[]);
        },
    );
    t.case("対の「)」のない引数の並び", || {
        assert_diagnostics("fn f(a: int;\n", &[spans(SYN, 1, 12, 1)]);
        assert_trees("fn f(a: int;\n", &[]);
    });
    t.case(
        "デコレータの適用で終わるファイルの診断は、ファイルの終わり",
        || {
            assert_diagnostics("@m(1)", &[at_end(SYN)]);
        },
    );
    t.case(
        "ファイルの終わりは、最後の字句の後ろの、改行で終わらないコメントの後ろ",
        || {
            assert_diagnostics("state s: int /* 捨てる */", &[at_end(SYN)]);
        },
    );
    // `plugins/language/spec/grammar.hozo`「予約語」の表の語は、名前の位置に書けない。
    for word in [
        "namespace",
        "model",
        "scalar",
        "union",
        "state",
        "fn",
        "op",
        "exception",
        "effect",
        "read",
        "classify",
        "decorator",
        "bind",
        "ambient",
        "export",
        "override",
        "extends",
        "of",
        "on",
        "to",
        "by",
        "for",
        "as",
        "effects",
        "reads",
        "throws",
        "prevents",
        "keeps",
        "catches",
        "recovers",
        "halts",
        "ignores",
        "any",
        "case",
        "val",
        "return",
        "match",
        "disjoint",
        "collect",
        "default",
        "else",
        "none",
        "throw",
        "try",
        "catch",
        "true",
        "false",
    ] {
        t.case(
            &format!("宣言の名前に、予約語は書けない: {word}"),
            || {
                let len = i64::try_from(word.chars().count()).unwrap();
                assert_diagnostics(&format!("state {word}: int;\n"), &[spans(SYN, 1, 7, len)]);
            },
        );
    }
    // 核の型と形の名前、文脈キーワード、予約語から外した語は、予約語でない。
    for word in [
        "string", "list", "never", "post", "outer", "field", "is", "const", "_x1",
    ] {
        t.case(
            &format!("予約語でない語は、宣言の名前に書ける: {word}"),
            || {
                assert_diagnostics(&format!("state {word}: int;\n"), &[]);
            },
        );
    }
    // 名前でない字句（記号とリテラル）は、名前の位置に書けない。
    for text in [
        ")", ",", "@", "=", "<", ">", "?", "|", "=>", "->", "...", "1", "1.5", "\"x\"", "5m",
    ] {
        t.case(
            &format!("宣言の名前に、名前でない字句は書けない: {text}"),
            || {
                let len = i64::try_from(text.chars().count()).unwrap();
                assert_diagnostics(&format!("fn {text}();\n"), &[spans(SYN, 1, 4, len)]);
            },
        );
    }
    // 説明のコメントの中の、タグ（`plugins/language/spec/grammar.hozo`「ドキュメンテーションコメント」）。
    let more_tags: &[(&str, &str, &'static str)] = &[
        (
            "タグ: 名前のない @param",
            "/**\n * 説明\n * @param\n */\nfn f(x: int);\n",
            "@param",
        ),
        (
            "タグ: 説明のある @see",
            "/**\n * @see a.b 説明\n */\nfn f();\n",
            "@see",
        ),
        (
            "タグ: 名前空間の説明のコメントの、文章のないデコレータのタグ",
            "/**\n * 文章のないタグ\n * @note.mark\n */\nnamespace a {\n}\n",
            "@note.mark",
        ),
    ];
    for (name, content, tag) in more_tags {
        t.case(name, || assert_diagnostics(content, &[starts(SYN, tag)]));
    }
    t.case(
        "タグ: 説明のコメント一つが出す診断は、一つまで",
        || {
            assert_diagnostics(
                "/**\n * @note.mark\n * @param\n */\nfn f();\n",
                &[anywhere(SYN)],
            );
        },
    );
    t.case(
            "タグ: 形の正しいタグに、字句と構文の診断はない: @param、@throws、@see、文章のあるデコレータのタグ",
            || {
                assert_diagnostics(
                    "namespace a {\n  exception Gone;\n  fn b();\n}\n/**\n * 説明\n * @param id 番号\n * @throws a.Gone なくなった\n * @see a.b\n * @note.context 文章\n */\nfn f(id: string): throws a.Gone;\n",
                    &[spans(MISSING, 10, 5, 12)],
                );
            },
        );
    t.case(
        "タグ: 名前空間の説明のコメントにも、言語のタグは書ける",
        || {
            assert_diagnostics(
                "/**\n * 説明\n * @see a.b\n */\nnamespace a {\n  fn b();\n}\n",
                &[],
            );
        },
    );
    // 字句の読み（`plugins/language/spec/grammar.hozo`「リテラル」「識別子」）と、本体の要素と宣言の、終わりの字句。
    t.case(
        "小数のリテラルは、「.」の後ろに数字が要る: 「1.」は、整数と「.」",
        || {
            assert_diagnostics("model M { n: 1.; }\n", &[at(SYN, ".")]);
        },
    );
    t.case(
        "model: フィールドの名前に、export を書ける",
        || {
            assert_diagnostics("model M { export: int; }\n", &[]);
        },
    );
    t.case(
        "union: 名前だけのメンバーの、二つ目から後ろの要素に、予約語は書けない",
        || {
            assert_diagnostics("union U { a.else; }\n", &[at(SYN, "a.else")]);
        },
    );
    t.case("op: 引数の型に、丸括弧は書けない", || {
        assert_diagnostics("fn f(a: (int));\n", &[spans(SYN, 1, 9, 1)]);
    });
    t.case(
        "model: フィールドの終わりの「;」が足りなければ、本体を閉じる「}」",
        || {
            assert_diagnostics("model M { x: int }\n", &[at(SYN, "}")]);
        },
    );
    t.case(
        "model: 本体を閉じないまま、ファイルが終わる",
        || {
            assert_diagnostics("model M {\n", &[at_end(SYN)]);
        },
    );
    t.case(
        "model: 本体の、最後のフィールドの後ろで、ファイルが終わる",
        || {
            assert_diagnostics("model M { x: int;\n", &[at_end(SYN)]);
        },
    );
    t.case("ファイルの頭の、対のない「}」", || {
        assert_diagnostics("}\nfn g();\n", &[spans(SYN, 1, 1, 1)]);
    });
    t.case("名前空間の後ろの、対のない「}」", || {
        assert_diagnostics("namespace a {\n}\n}\nfn g();\n", &[spans(SYN, 3, 1, 1)]);
    });
    t.case("宣言の後ろの、対のない「}」", || {
        assert_diagnostics("fn f();\n}\nfn g();\n", &[spans(SYN, 2, 1, 1)]);
    });
    // 本体のない宣言の終端は `;`（`plugins/language/spec/grammar.hozo`「関数の宣言」「exception / effect / read」）。
    let unclosed_ends: &[(&str, &str, i64)] = &[
        ("op: 本体のない宣言の後ろの「}」", "fn f() }\n", 8),
        (
            "exception: 本体のない宣言の後ろの「}」",
            "exception E }\n",
            13,
        ),
    ];
    for (name, content, col) in unclosed_ends {
        t.case(name, || {
            assert_diagnostics(content, &[spans(SYN, 1, *col, 1)]);
        });
    }
    t.case(
        "デコレータの適用: 閉じない引数の並びの後ろの「;」",
        || {
            assert_diagnostics("@a.b(1;\nfn f();\n", &[spans(SYN, 1, 7, 1)]);
        },
    );
    t.case(
        "デコレータの適用: 閉じない引数の並びの後ろの、宣言の頭",
        || {
            assert_diagnostics("@a.b(1\nfn f(x: int);\n", &[spans(SYN, 2, 1, 2)]);
        },
    );
    t.case("タグ: 名前のない @throws", || {
        assert_diagnostics("/**\n * @throws\n */\nfn f();\n", &[starts(SYN, "@throws")]);
    });
}
