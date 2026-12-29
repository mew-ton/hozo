//! `Requirement.ANALYZER_REQ61` のケース。

use super::*;

pub(super) fn analyzer_req61(t: &mut Suite) {
    t.case(
            "行ごとに、頭の空白、`*` 一つ、空白一つ、終わりの空白を除く。`body` は、頭と終わりの空の行を除き、`summary` は、最初の空の行より前。コメントを付けない宣言は、持たない",
            || {
                let got = clean_ir(concat!(
                    "/**\n",
                    " * 最初の  段落\n",
                    " *   字下げ   \n",
                    " *\n",
                    " * 次の段落\n",
                    " *\n",
                    " */\n",
                    "model M { }\n",
                    "/** 一行 */\n",
                    "model N { }\n",
                    "/** */\n",
                    "model O { }\n",
                    "/**\n",
                    "   星のない行\n",
                    " *星の後ろに空白のない行\n",
                    " */\n",
                    "model P { }\n",
                    "model Q { }\n",
                ));
                assert_eq!(
                    descriptions(&got, ""),
                    [
                        ("M", Some(&prose("最初の  段落\n  字下げ", "最初の  段落\n  字下げ\n\n次の段落"))),
                        ("N", Some(&prose("一行", "一行"))),
                        ("O", Some(&prose("", ""))),
                        ("P", Some(&prose("星のない行\n星の後ろに空白のない行", "星のない行\n星の後ろに空白のない行"))),
                        ("Q", None),
                    ]
                );
            },
        );
    t.case(
            "`params`、`throws`、`see` は、タグごとに、書いた順。タグの後ろの、タグでない行は、そのタグの続きで、`body` に入らない。例外を指さない `@throws` と、宣言を指さない `@see` は、代わり",
            || {
                let content = concat!(
                    "namespace a {\n",
                    "  exception E;\n",
                    "  model M { }\n",
                    "  /**\n",
                    "   * 要約\n",
                    "   *\n",
                    "   * @param m 入力\n",
                    "   *   続き\n",
                    "   *\n",
                    "   * @param n\n",
                    "   * @throws E   失敗\n",
                    "   * @throws M\n",
                    "   * @throws g\n",
                    "   * @throws Nope 文章\n",
                    "   * @see g\n",
                    "   * 本文ではない\n",
                    "   * @see M\n",
                    "   * @see Nope\n",
                    "   */\n",
                    "  fn f(m: M, n: M): M throws E;\n",
                    "  fn g();\n",
                    "}\n",
                );
                let got = ir(content);
                assert_eq!(
                    described(&got, "a", "a.f"),
                    Some(&Doc {
                        summary: "要約".to_string(),
                        body: "要約".to_string(),
                        params: vec![doc_param("m", "入力\n  続き"), doc_param("n", "")],
                        throws: vec![
                            doc_throws("a.E", "失敗"),
                            doc_throws(MISSING_EXCEPTION, ""),
                            doc_throws(MISSING_EXCEPTION, ""),
                            doc_throws(MISSING_EXCEPTION, "文章"),
                        ],
                        see: vec!["a.g".to_string(), "a.M".to_string(), MISSING_DECL.to_string()],
                    })
                );
            },
        );
    t.case(
            "`@see` は、どの種類の宣言も指す。名前空間を指す名前、宣言の先を辿る名前、頭に誤りのある宣言の名前は、代わり",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        concat!(
                            "namespace a { model M { id: string; } decorator fn d(); }\n",
                            "namespace b {\n",
                            "  /**\n",
                            "   * @see a.M\n",
                            "   * @see a.d\n",
                            "   * @see a\n",
                            "   * @see a.M.id\n",
                            "   * @see broken\n",
                            "   */\n",
                            "  model N { }\n",
                            "  state broken list<N>;\n",
                            "}\n",
                        ),
                    )],
                    &[],
                )
                .program;
                let doc = described(&got, "b", "b.N").expect("want the description of b.N");
                assert_eq!(doc.see, ["a.M", "a.d", MISSING_DECL, MISSING_DECL, MISSING_DECL]);
            },
        );
    t.case(
        "誤りのあるタグと、デコレータのタグは、続きの行ごと、入らない",
        || {
            let got = analyzed(
                &[(
                    PATH,
                    concat!(
                        "namespace x { decorator fn note(text: string); }\n",
                        "/**\n",
                        " * 本文\n",
                        " *\n",
                        " * @param\n",
                        " *   誤りのあるタグの続き\n",
                        " * @x.note 文章\n",
                        " *   デコレータのタグの続き\n",
                        " * @see f 余り\n",
                        " * @throws\n",
                        " * @param m 後ろのタグ\n",
                        " */\n",
                        "fn f(m: string);\n",
                    ),
                )],
                &[],
            )
            .program;
            assert_eq!(
                described(&got, "", "f"),
                Some(&Doc {
                    params: vec![doc_param("m", "後ろのタグ")],
                    ..prose("本文", "本文")
                })
            );
        },
    );
    t.case(
            "除いた後も、頭に空白の残る行と、`*` を二つ書いた行は、タグの行でない。`@param` の名前は、引数になくても、書いたまま",
            || {
                let got = ir(concat!(
                    "/**\n",
                    " * 本文\n",
                    " ** 星二つ\n",
                    " *   @param m 字下げは、本文\n",
                    " * @param nope 入力\n",
                    " *   @see f 字下げは、続き\n",
                    " */\n",
                    "fn f(m: string);\n",
                    "/** @param x 引数のない宣言 */\n",
                    "model M { }\n",
                ));
                assert_eq!(
                    described(&got, "", "f"),
                    Some(&Doc {
                        params: vec![doc_param("nope", "入力\n  @see f 字下げは、続き")],
                        ..prose("本文\n* 星二つ\n  @param m 字下げは、本文", "本文\n* 星二つ\n  @param m 字下げは、本文")
                    })
                );
                assert_eq!(
                    described(&got, "", "M"),
                    Some(&Doc { params: vec![doc_param("x", "引数のない宣言")], ..prose("", "") })
                );
            },
        );
    t.case(
            "同じ名前の宣言は、先頭に書いたものを指す。頭に誤りのある宣言の名前と、名前空間でも宣言でもある所を通る名前は、代わり",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        concat!(
                            "model X { }\n",
                            "exception X;\n",
                            "exception Bad Bad;\n",
                            "namespace a { model b { } }\n",
                            "namespace a { namespace b { model c { } } }\n",
                            "/**\n",
                            " * @throws X\n",
                            " * @throws Bad\n",
                            " * @see X\n",
                            " * @see a.b.c\n",
                            " */\n",
                            "fn f();\n",
                        ),
                    )],
                    &[],
                )
                .program;
                let doc = described(&got, "", "f").expect("want the description of f");
                assert_eq!(doc.throws, [doc_throws(MISSING_EXCEPTION, ""), doc_throws(MISSING_EXCEPTION, "")]);
                assert_eq!(doc.see, ["X", MISSING_DECL]);
            },
        );
    t.case(
            "名前空間のコメントのタグの名前は、ブロックを書いた所から探す。ファイルは、渡した順",
            || {
                let outer = "namespace b {\n  model X { }\n  /**\n   * @see X\n   * @see Y\n   */\n  namespace c { model Y { } }\n}\n";
                let got = analyzed(&[(PATH, outer), ("spec/b.hozo", "/** 後 */\nnamespace n { }\n"), ("spec/c.hozo", "/** 先 */\nnamespace n { }\n")], &[]).program;
                let found = |name: &str| {
                    got.namespaces.iter().find(|space| space.name == name).and_then(|space| space.description.clone())
                };
                assert_eq!(found("b.c").map(|doc| doc.see), Some(vec!["b.X".to_string(), MISSING_DECL.to_string()]));
                assert_eq!(found("n").map(|doc| doc.summary), Some("後".to_string()));
            },
        );
    t.case(
            "どの種類の宣言も、model のフィールド、union のアームと、名前だけのメンバー、classify のケースも、前のコメントを持つ。開いた union のメンバーは、この union に書いたメンバーのコメント",
            || {
                let got = clean_ir(concat!(
                    "namespace a {\n",
                    "  /** scalar */ scalar S extends string;\n",
                    "  /** model */ model M { /** フィールド */ f: string; g: string; }\n",
                    "  /** union */ union U { /** アーム */ A: M; B: S; }\n",
                    "  /** 状態 */ state rows: list<M>;\n",
                    "  /** 例外 */ exception E;\n",
                    "  exception F;\n",
                    "  /** 効果 */ effect fn e(m: M): effects rows.post;\n",
                    "  /** 名前だけ */ union N { /** メンバー */ E; F; }\n",
                    "  /** 開く */ union O { /** 開いた */ N; }\n",
                    "  /** 読み取り */ read fn r(): M[] reads rows;\n",
                    "  /** 分類 */ classify C of M { /** ケース */ X; Y; }\n",
                    "  /** デコレータ */ decorator fn d();\n",
                    "  /** 付け先 */ decorator k for model;\n",
                    "  /** 別名 */ decorator al = d();\n",
                    "  /** op */ fn o();\n",
                    "  /** ambient */ ambient now: string;\n",
                    "}\n",
                ));
                let found: Vec<(&str, Option<&str>)> =
                    descriptions(&got, "a").into_iter().map(|(name, doc)| (name, summary(doc))).collect();
                assert_eq!(
                    found,
                    [
                        ("a.S", Some("scalar")),
                        ("a.M", Some("model")),
                        ("a.U", Some("union")),
                        ("a.rows", Some("状態")),
                        ("a.E", Some("例外")),
                        ("a.F", None),
                        ("a.e", Some("効果")),
                        ("a.N", Some("名前だけ")),
                        ("a.O", Some("開く")),
                        ("a.r", Some("読み取り")),
                        ("a.C", Some("分類")),
                        ("a.d", Some("デコレータ")),
                        ("a.k", Some("付け先")),
                        ("a.al", Some("別名")),
                        ("a.o", Some("op")),
                        ("a.now", Some("ambient")),
                    ]
                );
                let fields: Vec<Option<&str>> =
                    models(&got, "a")[0].fields.iter().map(|field| summary(field.description.as_ref())).collect();
                assert_eq!(fields, [Some("フィールド"), None]);
                let arms: Vec<Option<&str>> =
                    union_named(&got, "a.U").arms.iter().map(|arm| summary(arm.description.as_ref())).collect();
                assert_eq!(arms, [Some("アーム"), None]);
                let members = |name| -> Vec<Option<&str>> {
                    union_named(&got, name).members.iter().map(|member| summary(member.description.as_ref())).collect()
                };
                assert_eq!(members("a.N"), [Some("メンバー"), None]);
                assert_eq!(members("a.O"), [Some("開いた"), Some("開いた")]);
                let cases: Vec<Option<&str>> = classify_named(&got, "a.C")
                    .cases
                    .iter()
                    .map(|case| summary(case.description.as_ref()))
                    .collect();
                assert_eq!(cases, [Some("ケース"), None]);
            },
        );
    t.case(
            "名前空間は、コメントを付けたブロックのうち、仕様のファイル、語彙のファイルの順で、最初のもの。グローバルと、コメントを付けない名前空間は、持たない",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "namespace a { }\n/** 二つ目 */\nnamespace a { }\n/** 三つ目 */\nnamespace a { }\n/** 外 */\nnamespace b { /** 内 */ namespace c { } namespace e { } }\n",
                    )],
                    &[(HTTP, "/** 語彙 */\nnamespace a { }\n/** 語彙だけ */\nnamespace v { }\n")],
                );
                let found: Vec<(&str, Option<&str>)> = got
                    .program
                    .namespaces
                    .iter()
                    .map(|space| (space.name.as_str(), summary(space.description.as_ref())))
                    .collect();
                assert_eq!(
                    found,
                    [
                        ("", None),
                        ("a", Some("二つ目")),
                        ("b", Some("外")),
                        ("b.c", Some("内")),
                        ("b.e", None),
                        ("v", Some("語彙だけ")),
                    ]
                );
            },
        );
    t.case(
            "元から写したフィールドは、元のフィールドのコメント。コメントを付けた `override` は、替える",
            || {
                let got = clean_ir(concat!(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n",
                    "model B { /** 元 a */ a: string; /** 元 b */ b: string; c: string; }\n",
                    "model D extends B {\n",
                    "  /** 替えた */ @tag() override a;\n",
                    "  @tag() override b;\n",
                    "  /** 足した */ d: string;\n",
                    "}\n",
                ));
                let fields: Vec<(&str, Option<&str>)> = models(&got, "")[1]
                    .fields
                    .iter()
                    .map(|field| (field.name.as_str(), summary(field.description.as_ref())))
                    .collect();
                assert_eq!(
                    fields,
                    [("a", Some("替えた")), ("b", Some("元 b")), ("c", None), ("d", Some("足した"))]
                );
            },
        );
}
