use super::*;

/// op `trees` が返す、修飾と、デコレータの適用の木（`plugins/language/spec/grammar.hozo`「デコレータの適用」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn modifier_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "宣言の、説明のコメント、デコレータの適用、export",
                "/** 注文 */\n@db.table(\"orders\")\n@audited\nexport model Order { id: string; }\n",
                &["Model: /** 注文 */ @db.table(\"orders\") @audited export Order { id: string; }"],
            ),
            (
                "修飾を書いていない宣言",
                "model Order { id: string; }\n",
                &["Model: Order { id: string; }"],
            ),
            (
                "export だけの宣言",
                "export fn login();\n",
                &["Op: export login()"],
            ),
            (
                "Field と Override の修飾",
                "model B extends A {\n  /** 番号 */\n  @db.key id: string;\n  /** 作った時 */ @db.index override created;\n}\n",
                &["Model: B extends A { /** 番号 */ @db.key id: string; /** 作った時 */ @db.index override created; }"],
            ),
            (
                "UnionMember の修飾は、説明のコメント",
                "union U {\n  /** 用意できた */\n  Ready: M;\n  Failed: N;\n}\n",
                &["Union: U { /** 用意できた */ Ready: M; Failed: N; }"],
            ),
            (
                "ClassifyCase の修飾",
                "classify K of M {\n  /** 見つかった */\n  @http.status(200) Found;\n}\n",
                &["Classify: K of M { /** 見つかった */ @http.status(200) Found; }"],
            ),
            (
                "Decorator の名前は、DecoratorRef の字句",
                "@a.b.mark\n@effects\nfn f();\n",
                &["Op: @a.b.mark @effects f()"],
            ),
            (
                "Args: 括弧を書いていなければ、空。空の括弧も、空",
                "@m\n@n()\nfn f();\n",
                &["Op: @m @n f()"],
            ),
            (
                "Arg: 位置で渡す引数と、名前を付けた引数",
                "@m(1, name: \"x\", flag: true)\nfn f();\n",
                &["Op: @m(1, name: \"x\", flag: true) f()"],
            ),
            (
                "ArgValue.Terms: リテラルか、名前を、「|」で並べる",
                "@m(A | b.C | \"d\", -1, 1.5, 5m)\nfn f();\n",
                &["Op: @m(A | b.C | \"d\", -1, 1.5, 5m) f()"],
            ),
            (
                "ArgValue.List: 角括弧の中の値",
                "@m([1, 2], keys: [A | B, [\"x\"], []])\nfn f();\n",
                &["Op: @m([1, 2], keys: [A | B, [\"x\"], []]) f()"],
            ),
            (
                "デコレータの宣言の、核の印は、decorators に入らない",
                "@repeatable\ndecorator filter(column: string) for read;\n@note(\"x\")\ndecorator sort(column: string) for read;\n",
                &[
                    "DecoratorFor: marks=[repeatable] filter(column: string) for read",
                    "DecoratorFor: marks=[] @note(\"x\") sort(column: string) for read",
                ],
            ),
            (
                "UnionMember の修飾は、説明のコメントだけ: デコレータの適用を書いたメンバーは、木に入らない",
                "union U { @m C: M; D: M; /** e */ E: N; }\n",
                &["Union: U { D: M; /** e */ E: N; }"],
            ),
        ],
    );
    t.case(
        "UnionMember の前のデコレータの適用は、SYN_REQ3",
        || {
            assert_diagnostics(
                "union U { @m C: M; D: M; }\n",
                &[on_line(SYN, 1), spans(MISSING, 1, 23, 1)],
            );
        },
    );
    tree_cases(
        t,
        &[
            (
                "ArgValue.Terms: 空白を含む文字列、0、true、修飾した名前も、字句一つ",
                "@m(\"a b\", \"s\", 0, -1, 1.5, true, 5m, a.b.C)\nfn f();\n",
                &["Op: @m(\"a b\", \"s\", 0, -1, 1.5, true, 5m, a.b.C) f()"],
            ),
            (
                "ArgValue.Terms: 複数行の文字列も、字句一つ",
                "@m(\"\"\"\n  a\n  \"\"\")\nfn f();\n",
                &["Op: @m(\"\"\"\n  a\n  \"\"\") f()"],
            ),
        ],
    );
    suite.finish();
}
