use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
