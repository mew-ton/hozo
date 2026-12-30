use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
            "節の名前の、最初の要素が、引数の名前なら、`$param:` の綴り（二つ目から先の要素は、残らない）。残りの引数も、同じ。包む相手を受ける引数と、宣言の名前は、引数に数えない。`implicit calls` は、引数の名前でも、表を引く",
            || {
                let got = ir("namespace a {\n  exception next;\n  state table: list<string>;\n  implicit fn hook(): void;\n  implicit fn write(): void;\n  decorator fn d(next: fn, error: any exception, table: any state, write: any effect, ...more: any exception):\n    throws error, next, more\n    outer throws error\n    catches error halts write\n    catches more recovers\n    reads table, table.rows\n    effects write, table.put\n    implicit calls write, hook {\n    next();\n  }\n  decorator fn e(): throws error reads table;\n}\n");
                let found = decorators(&got, "a");
                let d = found[0];
                assert_eq!(d.throws[0].exceptions, ["$param:error", "a.next", "$param:more"]);
                assert_eq!(d.outer_throws[0].exceptions, ["$param:error"]);
                assert_eq!(d.catches[0].exceptions, ["$param:error"]);
                assert_eq!(d.catches[0].halts.as_deref(), Some("$param:write"));
                assert_eq!(d.catches[1].exceptions, ["$param:more"]);
                let table = ReadRef::Direct(DirectRead { state: "$param:table".to_string() });
                assert_eq!(d.reads, [table]);
                assert_eq!(
                    d.implicit_calls,
                    [
                        Callee::Op(OpCallee { op: "a.write".to_string() }),
                        Callee::Op(OpCallee { op: "a.hook".to_string() }),
                    ]
                );
                assert_eq!(d.effects, [named_effect("$param:write"), named_effect("$param:table")]);
                assert_eq!(found[1].throws[0].exceptions, [MISSING_EXCEPTION]);
                assert_eq!(found[1].reads, [ReadRef::Direct(DirectRead { state: "a.table".to_string() })]);
            },
        );
    t.case(
            "`deprecated` は、`@deprecated(…)` に書いた文字列の値で、書かなければ、持たない。`any ambient` の `of` は `ambient` で、`of X` を書けば、`ambient` は `X` の型。末尾の `?` 一つは、引数を省ける印（`??` は、一つを型に残し、省ける印にならない）",
            || {
                let got = ir("namespace a {\n  model M { }\n  @deprecated(\"新しい形へ\\n移る\") decorator old for model;\n  @hint @deprecated(\"x\")\n  decorator fn env(a: any ambient, b: any ambient of string?, c: any ambient of M??, d: any ambient?);\n  decorator plain for model;\n}\n");
                let found = decorators(&got, "a");
                let reasons: Vec<Option<&str>> = found.iter().map(|each| each.deprecated.as_deref()).collect();
                assert_eq!(reasons, [Some("新しい形へ\n移る"), Some("x"), None]);
                let ambient = |of: Option<Type>| ParamType::Any(AnyParam { of: AnyOf::Ambient, on: None, case: None, ambient: of });
                let params: Vec<(&str, ParamType, bool)> = found[1]
                    .params
                    .iter()
                    .map(|param| (param.name.as_str(), param.type_.clone(), param.optional))
                    .collect();
                assert_eq!(
                    params,
                    [
                        ("a", ambient(None), false),
                        ("b", ambient(Some(core_type(CoreName::String))), true),
                        ("c", ambient(Some(optional_type(ref_type("a.M")))), false),
                        ("d", ambient(None), true),
                    ]
                );
            },
        );
    t.case(
            "名前付きデコレータ: `alias` の `target` は、元のデコレータ。指さなければ、代わり。`args` は、`=` の後ろの適用の、引数の表。ほかの並びは、空で、`fn` は、偽",
            || {
                let got = ir("namespace b { decorator far(name: string) for model; }\nnamespace a {\n  model M { }\n  decorator plain(name: string) for model;\n  decorator one = plain(\"x\");\n  decorator two = b.far(\"y\");\n  decorator three = Nope();\n  decorator four = M();\n}\n");
                let found = decorators(&got, "a");
                let targets: Vec<Option<&str>> = found
                    .iter()
                    .map(|each| each.alias.as_ref().map(|alias| alias.target.as_str()))
                    .collect();
                assert_eq!(
                    targets,
                    [None, Some("a.plain"), Some("b.far"), Some(MISSING_DECORATOR), Some(MISSING_DECORATOR)]
                );
                let one = found[1];
                assert_eq!(
                    one.alias.as_ref().map(|alias| alias.args.clone()),
                    Some(vec![Arg {
                        param: "name".to_string(),
                        value: ArgValue::Literal(LiteralValue {
                            literal: Literal::String(StringLiteral { value: "x".to_string() }),
                        }),
                    }])
                );
                assert!(!one.fn_ && one.params.is_empty() && one.targets.is_empty());
                assert!(one.case_targets.is_empty() && one.throws.is_empty());
            },
        );
    t.case(
            "同じ名前の宣言は、宣言ごとに、一つ。名前の指す宣言は、種類を問わず、先頭に書いたもの。頭に誤りのある宣言は、指さず、入らない",
            || {
                let got = ir("decorator twin for model;\ndecorator twin for state;\nmodel late { }\ndecorator late for model;\ndecorator broken model;\ndecorator a = twin();\ndecorator b = late();\ndecorator c = broken();\n");
                let found = decorators(&got, "");
                let names: Vec<&str> = found.iter().map(|each| each.name.as_str()).collect();
                assert_eq!(names, ["twin", "twin", "late", "a", "b", "c"]);
                assert_eq!(found[0].targets, [DecoratorTarget::Model]);
                assert_eq!(found[1].targets, [DecoratorTarget::State]);
                let targets: Vec<Option<&str>> = found[3..]
                    .iter()
                    .map(|each| each.alias.as_ref().map(|alias| alias.target.as_str()))
                    .collect();
                assert_eq!(targets, [Some("twin"), Some(MISSING_DECORATOR), Some(MISSING_DECORATOR)]);
            },
        );
    t.case(
        "IR の並びは、ほかの種類の宣言と合わせて、書いた順。語彙のファイルの宣言も入る",
        || {
            let got = analyzed(
                &[(
                    PATH,
                    "decorator a for model;\nmodel M { }\ndecorator fn b();\n",
                )],
                &[(HTTP, "decorator c for state;\n")],
            )
            .program;
            assert_eq!(decl_names(&got, ""), ["a", "M", "b", "c"]);
        },
    );
    t.case(
            "`implicit calls` に書いた、state の操作も、`DirectEffect` の `EffectCallee`",
            || {
                let got = ir("namespace a {\n  state rows: list<string>;\n  decorator fn d(): implicit calls rows.post;\n}\n");
                assert_eq!(
                    decorators(&got, "a")[0].implicit_calls,
                    [Callee::Effect(EffectCallee {
                        effect: direct_effect("a.rows", Operation::Post),
                    })]
                );
            },
        );
}
