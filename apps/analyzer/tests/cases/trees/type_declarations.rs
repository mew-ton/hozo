use super::*;

/// op `trees` が返す、`model`、`scalar`、`union`、`state`、`ambient` の宣言の木（`plugins/language/spec/grammar.hozo`「ファイルと宣言」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn type_declaration_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "ModelDecl: 名前と、extends の後ろの名前",
                "model Order extends shop.Base { id: string; }\n",
                &["Model: Order extends shop.Base { id: string; }"],
            ),
            (
                "ModelDecl: extends を書いていなければ、base は、ない",
                "model Order { }\n",
                &["Model: Order { }"],
            ),
            (
                "Field: 名前と、型",
                "model M { id: string; tags: list<string>[]; note: Text? on Kind.Short; state: \"open\"; }\n",
                &["Model: M { id: string; tags: list<string>[]; note: Text? on Kind.Short; state: lit(\"open\"); }"],
            ),
            (
                "Field: フィールドの名前は、予約語でもよい",
                "model M { op: string; override: string; }\n",
                &["Model: M { op: string; override: string; }"],
            ),
            (
                "Override: 型を書かない、型を書く、never",
                "model B extends A { override a; override b: string?; override c: never; override override: never; }\n",
                &["Model: B extends A { override a; override b: string?; override c: kw(never); override override: kw(never); }"],
            ),
            (
                "Index: キーの名前、キーの型、値の型",
                "model Attrs { [name: string]: string[]; }\n",
                &["Model: Attrs { [name: string]: string[]; }"],
            ),
            (
                "ScalarDecl: 名前と、extends の後ろの型",
                "scalar Count extends int;\nexport scalar Email extends string;\n",
                &["Scalar: Count extends int", "Scalar: export Email extends string"],
            ),
            (
                "ScalarDecl: ambient の字句。ambient の形で extends を書いていなければ、base は、ない",
                "ambient scalar Tree;\nexport ambient scalar B extends A;\n/** 木の葉 */\nambient scalar Leaf extends Tree;\n",
                &[
                    "Scalar: ambient Tree",
                    "Scalar: export ambient B extends A",
                    "Scalar: /** 木の葉 */ ambient Leaf extends Tree",
                ],
            ),
            (
                "ambient の次の字句が scalar でなければ、AmbientDecl",
                "ambient tree: Tree;\nambient scalar Tree;\nambient scalars: int;\n",
                &["Ambient: tree: Tree", "Scalar: ambient Tree", "Ambient: scalars: int"],
            ),
            (
                "UnionMember: 型、その場で書く model、名前だけ",
                "union Result {\n  Ready: { count: int; };\n  Failed: Broken[];\n  shop.Offline;\n  Local;\n  Empty: { };\n}\n",
                &["Union: Result { Ready: { count: int; }; Failed: Broken[]; shop.Offline; Local; Empty: { }; }"],
            ),
            (
                "UnionDecl: メンバーがなければ、空",
                "union U { }\n",
                &["Union: U { }"],
            ),
            (
                "StateDecl: 名前と、型",
                "state users: list<User>;\nstate token: Token?;\n",
                &["State: users: list<User>", "State: token: Token?"],
            ),
            (
                "AmbientDecl: 名前と、型（export も書ける）",
                "ambient now: datetime;\nexport ambient submitButton: Element;\n",
                &[
                    "Ambient: now: datetime",
                    "Ambient: export submitButton: Element",
                ],
            ),
        ],
    );
    suite.finish();
}
