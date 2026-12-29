//! `Requirement.LINT_REQ5` のケース。

use super::*;

pub(super) fn lint_req5(t: &mut Suite) {
    // 名前空間 d のデコレータ mark を、名前空間 a、a.b、a.b.c、z の model に、一つずつ付けた仕様。
    const NESTED: &str = "namespace d {\n  decorator mark for model;\n}\nnamespace a {\n  @d.mark\n  model A { id: string; }\n}\nnamespace a.b {\n  @d.mark\n  model B { id: string; }\n}\nnamespace a.b.c {\n  @d.mark\n  model C { id: string; }\n}\nnamespace z {\n  @d.mark\n  model Z { id: string; }\n}\n";
    t.case(
        "名前空間を対象にする単位は、namespace が、いちばん近い祖先か、その名前空間のもの",
        || {
            let program = program_with(NESTED, None, &[]);
            let all = emitting(vec![target("a", &[]), target("a.b", &[])], &[]);
            assert_eq!(holders(&program, &all, 0), ["a.A"]);
            assert_eq!(holders(&program, &all, 1), ["a.b.B", "a.b.c.C"]);
            let only = emitting(vec![target("a", &[])], &[]);
            assert_eq!(holders(&program, &only, 0), ["a.A", "a.b.B", "a.b.c.C"]);
        },
    );
    t.case("名前が、単位の namespace で始まるだけの名前空間は、対象でない", || {
            let content = "namespace d {\n  decorator mark for model;\n}\nnamespace ab {\n  @d.mark\n  model A { id: string; }\n}\n";
            let all = emitting(vec![target("a", &[])], &[]);
            assert_eq!(holders(&program_with(content, None, &[]), &all, 0), Vec::<String>::new());
        });
    t.case(
        "同じ namespace の単位は、どちらも、対象にする",
        || {
            let program = program_with(NESTED, None, &[]);
            let all = emitting(vec![target("z", &[]), target("z", &[])], &[]);
            assert_eq!(holders(&program, &all, 0), ["z.Z"]);
            assert_eq!(holders(&program, &all, 1), ["z.Z"]);
        },
    );
    t.case(
        "namespace が空の単位は、何も、対象にしない",
        || {
            let program = program_with(NESTED, None, &[]);
            let all = emitting(vec![target("", &[])], &[]);
            assert_eq!(holders(&program, &all, 0), Vec::<String>::new());
        },
    );
    t.case(
        "対象は、位置のファイルが、単位の files か、shared にある宣言だけ",
        || {
            let program = program_with(NESTED, None, &[]);
            let elsewhere = Target {
                files: vec!["spec/b.hozo".to_string()],
                ..target("a", &[])
            };
            let all = emitting(vec![elsewhere.clone()], &[]);
            assert_eq!(holders(&program, &all, 0), Vec::<String>::new());
            let shared = Emitting {
                shared: vec![PATH.to_string()],
                ..emitting(vec![elsewhere], &[])
            };
            assert_eq!(holders(&program, &shared, 0), ["a.A", "a.b.B", "a.b.c.C"]);
        },
    );
    t.case("語彙のファイルの宣言は、shared に、そのファイルがあれば、対象", || {
            let vocabulary = "namespace note {\n  decorator mark for model;\n  @mark\n  model N { id: string; }\n}\n";
            let program = program_with("namespace a {\n  fn f();\n}\n", Some(vocabulary), &[]);
            let all = emitting(vec![target("note", &[])], &[]);
            assert_eq!(holders(&program, &all, 0), Vec::<String>::new());
            let shared = Emitting { shared: vec![VOCABULARY.to_string()], ..all };
            assert_eq!(holders(&program, &shared, 0), ["note.N"]);
        });
    t.case("別のプロジェクトから読んだ宣言は、ファイルが files にあっても、対象でない", || {
            let other = "namespace b {\n  export decorator mark for model;\n  @mark\n  export model B { id: string; }\n}\n";
            let program = program_across("namespace a {\n  fn f(): b.B;\n}\n", other);
            let wide = Target { files: vec![PATH.to_string(), format!("{OTHER}/b.hozo")], ..target("b", &[]) };
            let all = emitting(vec![wide], &[]);
            assert_eq!(holders(&program, &all, 0), Vec::<String>::new());
        });
    t.case("見るのは、宣言と、フィールドと、ケースに付けたデコレータ。IR の順", || {
            let content = "namespace a {\n  decorator mark for model, classify, field;\n  decorator tag for case of never;\n  decorator fn wrap();\n  @wrap\n  fn f();\n  @mark\n  classify Role of never {\n    @tag\n    Admin;\n    @tag\n    Member;\n  }\n  @mark\n  model M {\n    @mark\n    id: string;\n    name: string;\n  }\n}\n";
            let all = emitting(vec![target("a", &[])], &[]);
            assert_eq!(
                holders(&program_with(content, None, &[]), &all, 0),
                ["a.f", "a.Role", "a.Role.Admin", "a.Role.Member", "a.M", "a.M.id"]
            );
        });
    // 本体のない a.plain、a.other と、本体のある a.logged、`@hint` の a.note を、op に付けた仕様。
    const KINDS: &str = "namespace a {\n  decorator fn plain();\n  decorator fn other();\n  decorator fn logged(next: fn) { next(); }\n  @hint\n  decorator note for op, field;\n  @plain\n  @other\n  @logged\n  @note\n  fn f();\n}\n";
    t.case(
        "CFG_REQ19 は、本体のない、@hint でないデコレータのうち、interpreted にないもの",
        || {
            let program = program_with(KINDS, None, &[]);
            let all = emitting(vec![target("a", &[])], &["a.other"]);
            assert_errors(targeted(&program, &all), KINDS, &[("CFG_REQ19", "@plain")]);
            let none = emitting(vec![target("a", &[])], &[]);
            assert_errors(
                targeted(&program, &none),
                KINDS,
                &[("CFG_REQ19", "@plain"), ("CFG_REQ19", "@other")],
            );
        },
    );
    t.case(
        "CFG_REQ2 は、単位の unsupported にあるデコレータ: 本体があっても、@hint でも",
        || {
            let program = program_with(KINDS, None, &[]);
            let all = emitting(
                vec![target("a", &["a.logged", "a.note", "a.absent"])],
                &["a.plain", "a.other"],
            );
            assert_errors(
                targeted(&program, &all),
                KINDS,
                &[("CFG_REQ2", "@logged"), ("CFG_REQ2", "@note")],
            );
        },
    );
    t.case(
        "同じ位置に、二つの規則の誤りがあれば、どちらも返す: 単位の中は、CFG_REQ2、CFG_REQ19 の順",
        || {
            let program = program_with(KINDS, None, &[]);
            let all = emitting(vec![target("a", &["a.plain"])], &["a.other"]);
            assert_errors(
                targeted(&program, &all),
                KINDS,
                &[("CFG_REQ2", "@plain"), ("CFG_REQ19", "@plain")],
            );
        },
    );
    t.case(
        "同じ位置の、同じ規則の誤りは、一度だけ: 後ろの単位では、誤りにしない",
        || {
            let program = program_with(KINDS, None, &[]);
            let all = emitting(
                vec![
                    target("a", &["a.logged"]),
                    target("a", &["a.logged", "a.note"]),
                ],
                &["a.plain", "a.other"],
            );
            assert_errors(
                targeted(&program, &all),
                KINDS,
                &[("CFG_REQ2", "@logged"), ("CFG_REQ2", "@note")],
            );
        },
    );
    t.case("同じ行の、別の位置の誤りは、どちらも返す", || {
            let content = "namespace a {\n  decorator fn plain();\n  decorator fn other();\n  @plain @other\n  fn f();\n}\n";
            let program = program_with(content, None, &[]);
            let all = emitting(vec![target("a", &["a.plain", "a.other"])], &["a.plain", "a.other"]);
            assert_errors(
                targeted(&program, &all),
                content,
                &[("CFG_REQ2", "@plain"), ("CFG_REQ2", "@other")],
            );
        });
    // 汎用デコレータ a.label を、名前付きデコレータ a.tagged を通して付けた所と、直に付けた所のある仕様。
    const NAMED: &str = "namespace a {\n  decorator label(name: string) for field;\n  decorator tagged = label(\"t\");\n  model M {\n    @tagged\n    id: string;\n    @label(\"u\")\n    name: string;\n  }\n}\n";
    t.case("名前付きデコレータを通した適用は、汎用デコレータの FQN でも、名前付きデコレータの FQN でも、照らす", || {
            let program = program_with(NAMED, None, &[]);
            let named = emitting(vec![target("a", &["a.tagged"])], &["a.tagged"]);
            assert_errors(
                targeted(&program, &named),
                NAMED,
                &[("CFG_REQ2", "@tagged"), ("CFG_REQ19", "@label")],
            );
            let general = emitting(vec![target("a", &["a.label"])], &["a.label"]);
            assert_errors(
                targeted(&program, &general),
                NAMED,
                &[("CFG_REQ2", "@tagged"), ("CFG_REQ2", "@label")],
            );
        });
    t.case("誤りの並びは、単位の順（Emitting.targets の順）で、仕様の中の順ではない", || {
            let content = "namespace d {\n  decorator early for model;\n  decorator late for model;\n}\nnamespace a {\n  @d.early\n  model A { id: string; }\n}\nnamespace b {\n  @d.late\n  model B { id: string; }\n}\n";
            let program = program_with(content, None, &[]);
            let all = emitting(
                vec![target("b", &["d.late"]), target("a", &["d.early"])],
                &["d.early", "d.late"],
            );
            assert_errors(
                targeted(&program, &all),
                content,
                &[("CFG_REQ2", "@d.late"), ("CFG_REQ2", "@d.early")],
            );
        });
    t.case(
        "指すデコレータの宣言が、IR にない適用は、CFG_REQ19 にしない",
        || {
            let content = "namespace a {\n  @absent\n  fn f();\n}\n";
            let program = program_with(content, None, &["RES_REQ1"]);
            let all = emitting(vec![target("a", &[])], &[]);
            assert_eq!(holders(&program, &all, 0), ["a.f"]);
            assert_eq!(targeted(&program, &all), vec![]);
        },
    );
    t.case("CFG_REQ19 のメッセージは、その宣言で取れる直し方を並べる", || {
            let content = "namespace a {\n  exception E;\n  state items: list<string>;\n  fn note();\n  decorator plain for model;\n  decorator fn bare();\n  decorator fn throwing(): throws E;\n  @entry\n  decorator fn door(): outer throws E;\n  @entry\n  decorator fn gate();\n  decorator fn catching(): catches E recovers;\n  decorator fn reading(): reads items;\n  decorator fn writing(): effects items.post;\n  decorator fn calling(): implicit calls note;\n  decorator fn outer(): outer throws E;\n  @plain\n  model M { id: string; }\n  @bare @throwing @door @gate @catching @reading @writing @calling @outer\n  fn f();\n}\n";
            let program = program_with(content, None, &[]);
            let all = emitting(vec![target("a", &[])], &[]);
            let errors = targeted(&program, &all);
            assert_eq!(errors[1].message, "@a.bare を解釈するトランスパイラが、hozo.toml のどの単位にもない（何も生成されない）。デコレータの宣言に本体を書く。または、解釈するトランスパイラを、hozo.toml の単位の transpilers に並べる。または、解釈されなくてよい印なら、デコレータの宣言に @hint を付ける");
            let got: Vec<(bool, bool, bool)> = errors
                .iter()
                .map(|error| {
                    let has = |part: &str| error.message.contains(part);
                    (has("本体を書く"), has("transpilers に並べる"), has("@hint を付ける"))
                })
                .collect();
            let want = [
                (false, true, true),
                (true, true, true),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
                (true, true, false),
            ];
            assert_eq!(got, want);
        });
    t.case("単位がなければ、誤りはない", || {
        let program = program_with(KINDS, None, &[]);
        assert_eq!(targeted(&program, &emitting(vec![], &[])), vec![]);
    });
    t.case("op `lint`: 段 targeted の診断は、ほかの段の後ろで、既定の重要度は、warning。設定で、変えられる", || {
            let content = "namespace a {\n  decorator fn plain();\n  @plain\n  fn f();\n  model low { id: string; }\n}\n";
            let program = program_with(content, None, &[]);
            let limits = Limits { max_bindings: 5, max_nesting: 3 };
            let all = emitting(vec![target("a", &["a.plain"])], &[]);
            let lint = |settings: Vec<Setting>| -> Vec<(String, Severity)> {
                let got = hozo_lint::ops()
                    .lint(&program, &limits, &settings, &all)
                    .unwrap_or_else(|err| panic!("lint: want no error, got {err}"));
                got.into_iter().map(|each| (each.code, each.severity)).collect()
            };
            let code = |code: &str, severity: Severity| (code.to_string(), severity);
            assert_eq!(
                lint(vec![]),
                vec![
                    code("NAME_REQ1", Severity::Warning),
                    code("CFG_REQ2", Severity::Warning),
                    code("CFG_REQ19", Severity::Warning),
                ]
            );
            let changed = vec![
                Setting { key: "unsupported-decorator".to_string(), level: Level::Error },
                Setting { key: "uninterpreted-decorator".to_string(), level: Level::Off },
            ];
            assert_eq!(
                lint(changed),
                vec![code("NAME_REQ1", Severity::Warning), code("CFG_REQ2", Severity::Error)]
            );
        });
}
