//! `Requirement.ANALYZER_REQ58` のケース。

use super::*;

pub(super) fn analyzer_req58(t: &mut Suite) {
    t.case(
            "`name`、`span`（説明のコメントは、入らない）、`params`、`returns`、節の並び。`carried` と `decorators` は、空で、`project`、`body` は、持たない。`signature` の `relations` と `successEffects` は、空",
            || {
                let op = "fn find(key: string, @tag() row: M): M throws Gone reads rows effects add calls leaf;";
                let content = format!(
                    "namespace a {{\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  model M {{ id: string; }}\n  exception Gone;\n  state rows: list<M>;\n  effect fn add(m: M): effects rows.post;\n  fn leaf(): void;\n  /** 説明 */\n  {op}\n}}\n"
                );
                let signed = Signature {
                    exceptions: vec!["a.Gone".to_string()],
                    effects: vec![named_effect("a.add")],
                    relations: vec![SignatureRelation {
                        exception: "a.Gone".to_string(),
                        effect: named_effect("a.add"),
                        state: EffectState::Unknown,
                    }],
                    success_effects: vec![SuccessEffect { effect: named_effect("a.add"), state: EffectState::Kept }],
                    reads: vec!["a.rows".to_string()],
                    pure: false,
                };
                let got = ir(&content);
                assert_eq!(
                    ops(&got, "a")[1],
                    &Op { uses: Vec::new(),
                        name: "a.find".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, op),
                        project: None,
                        exported: false,
                        implicit: false,
                        extern_: None,
                        params: vec![
                            OpParam {
                                name: "key".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![],
                                span: span_of(PATH, &content, "key: string"),
                            },
                            OpParam {
                                name: "row".to_string(),
                                type_: ref_type("a.M"),
                                decorators: vec![tagged("a.tag", &content, "@tag() row: M")],
                                span: span_of(PATH, &content, "@tag() row: M"),
                            },
                        ],
                        returns: Some(ref_type("a.M")),
                        effects: vec![named_effect("a.add")],
                        reads: vec![ReadRef::Direct(DirectRead { state: "a.rows".to_string() })],
                        calls: vec![Callee::Op(OpCallee { op: "a.leaf".to_string() })],
                        carried: Carried { reads: vec![], effects: vec![], calls: vec![] },
                        throws: vec![ThrowsClause { exceptions: vec!["a.Gone".to_string()], relations: vec![] }],
                        body: None,
                        inferred: Inferred { effects: vec![], reads: vec![] },
                        own: signed.clone(),
                        signature: signed,
                    }
                );
            },
        );
    t.case(
            "`span` は、最初のデコレータ、`@extern`、`export`、`implicit`、`fn` のうち、最初の字句から。`exported`、`implicit`、`extern` は、書いたとおり",
            || {
                let decorated = "@tag()\n@extern(\"lib/x.rs\") export fn a(): void;";
                let located = "@extern(\"lib/y.rs\") fn b(): void;";
                let exported = "export fn c(): void;";
                let implicit = "implicit fn d(): void;";
                let content = format!(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n{decorated}\n/** 説明 */\n{located}\n/** 説明 */\n{exported}\n/** 説明 */\n{implicit}\n"
                );
                let got = ir(&content);
                let found: Vec<(Span, bool, bool, Option<&str>)> = ops(&got, "")
                    .iter()
                    .map(|op| (op.span.clone(), op.exported, op.implicit, op.extern_.as_deref()))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (span_of(PATH, &content, decorated), true, false, Some("lib/x.rs")),
                        (span_of(PATH, &content, located), false, false, Some("lib/y.rs")),
                        (span_of(PATH, &content, exported), true, false, None),
                        (span_of(PATH, &content, implicit), false, true, None),
                    ]
                );
            },
        );
    t.case(
        "本体を書いた op の `span` は、本体の `}` まで",
        || {
            let op = "fn top(): void {\n  leaf();\n}";
            let content = format!("fn leaf(): void;\n{op}\n");
            let got = ir(&content);
            let found = ops(&got, "");
            assert_eq!(found[1].span, span_of(PATH, &content, op));
        },
    );
    t.case(
            "`returns`: 型の式は、その型。`never` は、`NeverType`。`void` と、書かないものは、持たない。指す先のない型は、代わり",
            || {
                let got = ir("namespace a {\n  model M { }\n  fn a(): M?;\n  fn b(): never;\n  fn c(): void;\n  fn d();\n  fn e(): Nope;\n}\n");
                let found: Vec<Option<Type>> = ops(&got, "a").iter().map(|op| op.returns.clone()).collect();
                assert_eq!(
                    found,
                    [
                        Some(optional_type(ref_type("a.M"))),
                        Some(Type::Never(NeverType {})),
                        None,
                        None,
                        Some(ref_type(MISSING_TYPE)),
                    ]
                );
            },
        );
    t.case(
            "`reads`: read は `NamedRead`、state は `DirectRead`、ほかは、代わり。節の順、書いた順で、中身の同じ要素は、最初の一つだけ",
            || {
                let got = ir("namespace b { state far: list<string>; }\nnamespace a {\n  model M { }\n  state rows: list<M>;\n  read fn byId(id: string): M? reads rows;\n  fn x(): void\n    reads byId, rows, Nope, M, b.far\n    reads a.rows, Gone, a.byId;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[0].reads,
                    [
                        named_read("a.byId"),
                        ReadRef::Direct(DirectRead { state: "a.rows".to_string() }),
                        named_read(MISSING_READ),
                        ReadRef::Direct(DirectRead { state: "b.far".to_string() }),
                    ]
                );
                assert!(found[1].reads.is_empty());
            },
        );
    t.case(
            "`effects`: 効果は `NamedEffect`、名前だけの union は、メンバーの順に開き、効果でないメンバーは、代わり。`状態.操作` は `DirectEffect`。ほかは、代わり。中身の同じ要素も、寄せない",
            || {
                let got = ir("namespace b { state far: nullable<string>; }\nnamespace a {\n  model M { }\n  exception Gone;\n  state rows: list<M>;\n  effect fn add(m: M): effects rows.post;\n  effect fn drop(m: M): effects rows.delete;\n  union Writes { drop; Gone; Nope; add; }\n  fn x(): void\n    effects add, Writes, rows.put, add\n    effects b.far.post, a.rows.delete, rows.put;\n  fn y(): void effects Nope, M, rows, nope.post, M.put, rows.patch;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[0].effects,
                    [
                        named_effect("a.add"),
                        named_effect("a.drop"),
                        named_effect(MISSING_EFFECT),
                        named_effect(MISSING_EFFECT),
                        named_effect("a.add"),
                        direct_effect("a.rows", Operation::Put),
                        named_effect("a.add"),
                        direct_effect("b.far", Operation::Post),
                        direct_effect("a.rows", Operation::Delete),
                        direct_effect("a.rows", Operation::Put),
                    ]
                );
                assert_eq!(found[1].effects, vec![named_effect(MISSING_EFFECT); 6]);
                assert!(found[2].effects.is_empty());
            },
        );
    t.case(
            "`effects`: 効果の名前の最後の要素が、操作の語でも、効果を指せば、`NamedEffect`",
            || {
                let got = ir("namespace a {\n  state rows: list<string>;\n  effect fn post(m: string): effects rows.post;\n  fn x(): void effects a.post;\n}\n");
                assert_eq!(ops(&got, "a")[0].effects, [named_effect("a.post")]);
            },
        );
    t.case(
            "`calls`: op は `OpCallee`、read は `ReadCallee`、効果は `EffectCallee`、ほかは、代わり。節の順、書いた順で、中身の同じ要素は、最初の一つだけ",
            || {
                let got = ir("namespace b { fn far(): void; }\nnamespace a {\n  model M { }\n  state rows: list<M>;\n  read fn byId(id: string): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn leaf(): void;\n  fn x(): void\n    calls leaf, byId, add, Nope, rows, b.far\n    calls a.leaf, M, a.add;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[1].calls,
                    [
                        Callee::Op(OpCallee { op: "a.leaf".to_string() }),
                        Callee::Read(ReadCallee { read: "a.byId".to_string() }),
                        Callee::Effect(EffectCallee { effect: named_effect("a.add") }),
                        Callee::Op(OpCallee { op: MISSING_FN.to_string() }),
                        Callee::Op(OpCallee { op: "b.far".to_string() }),
                    ]
                );
                assert!(found[2].calls.is_empty());
            },
        );
    t.case(
            "`throws`: 節ごとに、一つ。`exceptions` は、名前だけの union を開き、例外でないものは、代わり。`relations` は、書いた語",
            || {
                let got = ir("namespace a {\n  exception E;\n  exception F;\n  union Both { F; Nope; E; }\n  model M { }\n  state rows: list<string>;\n  effect fn add(m: string): effects rows.post;\n  fn x(): void\n    throws E, Both prevents effects\n    throws M, Nope keeps effects\n    throws F\n    throws E keeps effects prevents effects\n    effects add;\n  fn bare(): void;\n  implicit fn hook(): void throws F;\n}\n");
                let found = ops(&got, "a");
                let clause = |exceptions: &[&str], relations: &[RelationKind]| ThrowsClause {
                    exceptions: exceptions.iter().map(|name| name.to_string()).collect(),
                    relations: relations.iter().map(|kind| Relation { kind: kind.clone() }).collect(),
                };
                assert_eq!(
                    found[0].throws,
                    [
                        clause(&["a.E", "a.F", MISSING_EXCEPTION, "a.E"], &[RelationKind::Prevents]),
                        clause(&[MISSING_EXCEPTION, MISSING_EXCEPTION], &[RelationKind::Keeps]),
                        clause(&["a.F"], &[]),
                        clause(&["a.E"], &[RelationKind::Keeps, RelationKind::Prevents]),
                    ]
                );
                assert!(found[1].throws.is_empty());
                assert_eq!(found[2].throws, [clause(&["a.F"], &[])]);
                assert!(found[2].reads.is_empty() && found[2].effects.is_empty());
                assert!(found[2].calls.is_empty());
            },
        );
    t.case(
            "同じ名前の宣言が、いくつもあれば、名前の指す宣言は、種類を問わず、先頭に書いたもの。頭に誤りのある宣言は、指さない",
            || {
                let got = ir("state rows: list<string>;\nmodel twin { }\nfn twin(): void;\nfn leaf(): void;\nread fn leaf(): string reads rows;\nfn broken() void;\nfn x(): void calls twin, leaf;\nfn y(): void calls broken;\nmodel late { }\nstate late: list<string>;\neffect fn late(): effects rows.post;\nexception late;\nstate early: list<string>;\nmodel early { }\neffect fn gone() effects rows.post;\nfn z(): void throws late reads late, early effects late, late.post, early.post, gone;\n");
                let found = ops(&got, "");
                assert_eq!(
                    found[2].calls,
                    [
                        Callee::Op(OpCallee { op: MISSING_FN.to_string() }),
                        Callee::Op(OpCallee { op: "leaf".to_string() }),
                    ]
                );
                assert_eq!(found[3].calls, [Callee::Op(OpCallee { op: MISSING_FN.to_string() })]);
                let z = found[4];
                assert_eq!(z.throws[0].exceptions, [MISSING_EXCEPTION]);
                assert_eq!(
                    z.reads,
                    [
                        named_read(MISSING_READ),
                        ReadRef::Direct(DirectRead { state: "early".to_string() }),
                    ]
                );
                assert_eq!(
                    z.effects,
                    [
                        named_effect(MISSING_EFFECT),
                        named_effect(MISSING_EFFECT),
                        direct_effect("early", Operation::Post),
                        named_effect(MISSING_EFFECT),
                    ]
                );
            },
        );
    t.case(
        "IR の並びは、ほかの種類の宣言と合わせて、書いた順",
        || {
            let got = ir(
                "fn a(): void;\nscalar S extends string;\nimplicit fn b(): void;\nmodel M { }\n",
            );
            assert_eq!(decl_names(&got, ""), ["a", "S", "b", "M"]);
        },
    );
    t.case(
        "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
        || {
            let got = analyzed(
                &[(PATH, "fn x() void;\nfn y(): void;\n")],
                &[(HTTP, "implicit fn z(): void;\n")],
            )
            .program;
            assert_eq!(decl_names(&got, ""), ["y", "z"]);
        },
    );
    t.case(
            "`calls` に書いた、state の操作は、`DirectEffect` の `EffectCallee`。state でない宣言の先は、`$missing:fn`",
            || {
                let got = ir("namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  fn f(): calls rows.post, rows.delete, M.put;\n}\n");
                let direct = |operation| {
                    Callee::Effect(EffectCallee {
                        effect: direct_effect("a.rows", operation),
                    })
                };
                assert_eq!(
                    ops(&got, "a")[0].calls,
                    [
                        direct(Operation::Post),
                        direct(Operation::Delete),
                        Callee::Op(OpCallee {
                            op: "$missing:fn".to_string()
                        }),
                    ]
                );
            },
        );
}
