use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
