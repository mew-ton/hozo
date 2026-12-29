use super::*;

pub(super) fn cases(t: &mut Suite) {
    const KINDS: &str = "decorator k(onScalar: string) for scalar;\n  decorator k(onModel: string) for model;\n  decorator k(onUnion: string) for union;\n  decorator k(onState: string) for state;\n  decorator k(onException: string) for exception;\n  decorator k(onEffect: string) for effect;\n  decorator k(onRead: string) for read;\n  decorator k(onClassify: string) for classify;\n  decorator fn k(next: fn, onOp: string);\n  decorator k(onDecorator: string) for decorator;\n  decorator k(onField: string) for field;\n  decorator k(onCase: string) for case;\n  decorator k(onParam: string) for param;\n";
    t.case(
            "要素の前の適用一つは、`Application` 一つ: `decorator` は、指す宣言の `name`、`via` は、持たず、`span` は、`@` から `)` まで（引数を書かなければ、名前まで）",
            || {
                let content = "namespace a {\n  decorator tag(label: string, n: int) for model;\n  decorator plain for model;\n  @tag(\"x\", n: 3)\n  @plain\n  model M { }\n}\n";
                let got = clean_ir(content);
                assert_eq!(
                    applications(&got, "a", "a.M"),
                    [
                        Application {
                            decorator: "a.tag".to_string(),
                            via: None,
                            args: vec![
                                Arg {
                                    param: "label".to_string(),
                                    value: ArgValue::Literal(LiteralValue {
                                        literal: Literal::String(StringLiteral { value: "x".to_string() }),
                                    }),
                                },
                                Arg {
                                    param: "n".to_string(),
                                    value: ArgValue::Literal(LiteralValue {
                                        literal: Literal::Int(IntLiteral { value: 3 }),
                                    }),
                                },
                            ],
                            span: span_of(PATH, content, "@tag(\"x\", n: 3)"),
                        },
                        Application {
                            decorator: "a.plain".to_string(),
                            via: None,
                            args: vec![],
                            span: span_of(PATH, content, "@plain"),
                        },
                    ]
                );
            },
        );
    t.case(
            "同じ名前のデコレータの宣言は、付けた要素の、付け先の種類を `targets` に持つ、先頭のものに結ぶ: 宣言は、頭の語（op は `op`、デコレータの宣言は `decorator`）。核の印は、適用でない",
            || {
                let content = format!(
                    "namespace a {{\n  {KINDS}  @k(\"v\") scalar S extends string;\n  @k(\"v\") model M {{ f: string; }}\n  @k(\"v\") union U {{ A: M; }}\n  @k(\"v\") state s: single<int>;\n  @k(\"v\") exception E(p: string);\n  @k(\"v\") effect fn e(p: int): effects s.put;\n  @k(\"v\") read fn r(p: int): int reads s;\n  @k(\"v\") classify C of int {{ Low; High; }}\n  @k(\"v\") fn o(p: int): void;\n  @k(\"v\")\n  @hint\n  decorator d for model;\n}}\n"
                );
                let got = ir(&content);
                let found: Vec<(&str, Vec<String>)> = ["S", "M", "U", "s", "E", "e", "r", "C", "o", "d"]
                    .into_iter()
                    .map(|name| (name, bound(applications(&got, "a", &format!("a.{name}")))))
                    .collect();
                let want = |name: &'static str, param: &str| (name, vec![format!("a.k({param}: \"v\")")]);
                assert_eq!(
                    found,
                    [
                        want("S", "onScalar"),
                        want("M", "onModel"),
                        want("U", "onUnion"),
                        want("s", "onState"),
                        want("E", "onException"),
                        want("e", "onEffect"),
                        want("r", "onRead"),
                        want("C", "onClassify"),
                        want("o", "onOp"),
                        want("d", "onDecorator"),
                    ]
                );
            },
        );
    t.case(
            "model のフィールドと `override` の種類は `field`、classify のケースは `case`、op、exception、effect、read の引数は `param`",
            || {
                let content = format!(
                    "namespace a {{\n  {KINDS}  state s: single<int>;\n  model M {{ @k(\"v\") f: string; g: string; }}\n  model N extends M {{ @k(\"w\") override g: string; }}\n  exception E(@k(\"v\") p: string);\n  effect fn e(@k(\"v\") p: int): effects s.put;\n  read fn r(@k(\"v\") p: int): int reads s;\n  classify C of int {{ @k(\"v\") Low; High; }}\n  fn o(q: int, @k(\"v\") p: int): void;\n}}\n"
                );
                let got = ir(&content);
                let spaces = models(&got, "a");
                let fields: Vec<(&str, Vec<String>)> = spaces
                    .iter()
                    .flat_map(|model| &model.fields)
                    .map(|field| (field.name.as_str(), bound(&field.decorators)))
                    .collect();
                let on_field = |text: &str| vec![format!("a.k(onField: {text:?})")];
                assert_eq!(
                    fields,
                    [
                        ("f", on_field("v")),
                        ("g", vec![]),
                        ("f", on_field("v")),
                        ("g", on_field("w")),
                    ]
                );
                let cases: Vec<Vec<String>> = classify_named(&got, "a.C")
                    .cases
                    .iter()
                    .map(|case| bound(&case.decorators))
                    .collect();
                assert_eq!(cases, [vec!["a.k(onCase: \"v\")".to_string()], vec![]]);
                let on_param = vec!["a.k(onParam: \"v\")".to_string()];
                for name in ["a.E", "a.e", "a.r"] {
                    let params: Vec<Vec<String>> = param_applications(&got, "a", name)
                        .into_iter()
                        .map(bound)
                        .collect();
                    assert_eq!(params, std::slice::from_ref(&on_param), "{name}");
                }
                let params: Vec<Vec<String>> = param_applications(&got, "a", "a.o")
                    .into_iter()
                    .map(bound)
                    .collect();
                assert_eq!(params, [vec![], on_param]);
            },
        );
    t.case(
            "指す宣言がない適用は、`decorator` が、代わり `$missing:decorator` で、`args` は、空: 宣言のない名前、デコレータでない宣言の名前、付け先の種類を持たない宣言",
            || {
                let content = "namespace a {\n  decorator onState(n: int) for state;\n  model Other { }\n  @nope(1)\n  @Other(2)\n  @onState(3)\n  model M { }\n}\n";
                let got = ir(content);
                let found = applications(&got, "a", "a.M");
                assert_eq!(bound(found), vec![format!("{MISSING_DECORATOR}()"); 3]);
                let spans: Vec<&Span> = found.iter().map(|application| &application.span).collect();
                assert_eq!(
                    spans,
                    [
                        &span_of(PATH, content, "@nope(1)"),
                        &span_of(PATH, content, "@Other(2)"),
                        &span_of(PATH, content, "@onState(3)"),
                    ]
                );
            },
        );
    t.case(
            "名前付きデコレータを指す適用: `decorator` は、その `alias.target`、`via` は、その `name`、`args` は、その `alias.args`。値の名前は、名前付きデコレータの名前空間から探す。名前付きデコレータを元にした名前付きデコレータの `alias.args` は、名前を書いた引数だけ。同じ名前の宣言が、いくつもある元は、先頭の宣言の引数",
            || {
                let content = "namespace b {\n  model T { }\n  decorator tag(label: string, what: any model) for model;\n  export decorator short = tag(\"x\", T);\n  export decorator lost = nope(\"x\", n: 1);\n  export decorator twice = short(\"y\", extra: 1);\n  decorator many(first: string) for model;\n  decorator many(second: string) for scalar;\n  export decorator first = many(\"z\");\n}\nnamespace a {\n  model T { }\n  @b.short(\"ignored\")\n  @b.lost\n  @b.twice\n  @b.first\n  model M { }\n}\n";
                let got = ir(content);
                let found = applications(&got, "a", "a.M");
                assert_eq!(
                    bound(found),
                    [
                        "b.tag via b.short(label: \"x\", what: ref b.T)".to_string(),
                        format!("{MISSING_DECORATOR} via b.lost()"),
                        "b.short via b.twice(extra: 1)".to_string(),
                        "b.many via b.first(first: \"z\")".to_string(),
                    ]
                );
                assert_eq!(found[0].span, span_of(PATH, content, "@b.short(\"ignored\")"));
                let alias = decorators(&got, "b")
                    .into_iter()
                    .find(|decorator| decorator.name == "b.short")
                    .and_then(|decorator| decorator.alias.clone());
                assert_eq!(alias.map(|alias| (alias.target, alias.args)), Some(("b.tag".to_string(), found[0].args.clone())));
            },
        );
    t.case(
            "名前付きデコレータは、元の、先頭の宣言が当たる要素に、当たる。元が、名前付きデコレータか、ないときは、どの要素にも当たる。当たらない適用は、代わりで、`via` を持たない",
            || {
                let content = "namespace a {\n  decorator tag(label: string) for state;\n  decorator short = tag(\"x\");\n  decorator many(first: string) for scalar;\n  decorator many(second: string) for model;\n  decorator first = many(\"z\");\n  decorator twice = short();\n  decorator lost = nope(\"x\");\n  @short @first @twice @lost\n  model M { }\n  @short\n  state s: single<int>;\n  @first\n  scalar S extends string;\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    [
                        format!("{MISSING_DECORATOR}()"),
                        format!("{MISSING_DECORATOR}()"),
                        "a.short via a.twice()".to_string(),
                        format!("{MISSING_DECORATOR} via a.lost()"),
                    ]
                );
                assert_eq!(bound(applications(&got, "a", "a.s")), ["a.tag via a.short(label: \"x\")"]);
                assert_eq!(bound(applications(&got, "a", "a.S")), ["a.many via a.first(first: \"z\")"]);
            },
        );
    t.case(
            "classify のケースに付けた適用は、`caseTargets` のどれかが、その classify に当たる、先頭の宣言に結ぶ: classify の名前、対象の型、絞りのない `case`。どれも当たらなければ、代わり",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  state rows: list<M>;\n  decorator byName(n: string) for case of Size;\n  decorator byType(t: string) for case of M;\n  decorator byNever(v: string) for case of never;\n  decorator anyCase(a: string) for case of any;\n  decorator bare(b: string) for case;\n  decorator mixed(m: string) for op, case of never, case of Size;\n  classify Size of M { @byName(\"v\") @byType(\"v\") @byNever(\"v\") @anyCase(\"v\") @bare(\"v\") @mixed(\"v\") Small; Large; }\n  classify Actor of never { @byName(\"v\") @byType(\"v\") @byNever(\"v\") @anyCase(\"v\") @bare(\"v\") @mixed(\"v\") Customer; }\n  classify Other of N { @byName(\"v\") @byType(\"v\") @byNever(\"v\") @mixed(\"v\") A; B; }\n  classify Maybe of M? { @byType(\"v\") @bare(\"v\") Here: M? as M; Gone: M? as else; }\n  classify Load of rows { @byType(\"v\") @byNever(\"v\") @anyCase(\"v\") Idle; Busy; }\n}\n";
                let got = ir(content);
                let first = |name: &str| bound(&classify_named(&got, name).cases[0].decorators);
                let lost = format!("{MISSING_DECORATOR}()");
                assert_eq!(
                    first("a.Size"),
                    [
                        "a.byName(n: \"v\")".to_string(),
                        "a.byType(t: \"v\")".to_string(),
                        lost.clone(),
                        "a.anyCase(a: \"v\")".to_string(),
                        "a.bare(b: \"v\")".to_string(),
                        "a.mixed(m: \"v\")".to_string(),
                    ]
                );
                assert_eq!(
                    first("a.Actor"),
                    [
                        lost.clone(),
                        lost.clone(),
                        "a.byNever(v: \"v\")".to_string(),
                        "a.anyCase(a: \"v\")".to_string(),
                        "a.bare(b: \"v\")".to_string(),
                        "a.mixed(m: \"v\")".to_string(),
                    ]
                );
                assert_eq!(first("a.Other"), vec![lost.clone(); 4]);
                assert_eq!(first("a.Maybe"), [lost.clone(), "a.bare(b: \"v\")".to_string()]);
                assert_eq!(first("a.Load"), [lost.clone(), lost, "a.anyCase(a: \"v\")".to_string()]);
            },
        );
    t.case(
            "同じ名前の、ケースのデコレータの宣言は、その classify に当たる、先頭のものに結ぶ。対象の型が、代わりを含めば、どの classify にも当たる",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  decorator d(byType: string) for case of M;\n  decorator d(onModel: string) for model;\n  decorator lost(l: string) for case of Nope;\n  classify Size of M { @d(\"v\") @lost(\"v\") Small; Large; }\n  classify Actor of never { @d(\"v\") @lost(\"v\") Customer; }\n  classify Gone of Missing { @d(\"v\") A; B; }\n}\n";
                let got = ir(content);
                let first = |name: &str| bound(&classify_named(&got, name).cases[0].decorators);
                assert_eq!(first("a.Size"), ["a.d(byType: \"v\")", "a.lost(l: \"v\")"]);
                assert_eq!(first("a.Actor"), [format!("{MISSING_DECORATOR}()"), "a.lost(l: \"v\")".to_string()]);
                assert_eq!(first("a.Gone"), ["a.d(byType: \"v\")"]);
            },
        );
    t.case(
            "引数の表: 名前を書いた引数は、書いた名前。位置の引数は、同じ位置の宣言の引数の `name`。同じ位置に、宣言の引数がなければ、並べない",
            || {
                let content = "decorator d(first: string, second: int) for model;\n@d(1, 2, 3, second: 4, other: 5)\nmodel M { }\n@d(\"x\")\nmodel N { }\n@d(second: 1, first: 2)\nmodel Named { }\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "", "M")),
                    ["d(first: 1, second: 2, second: 4, other: 5)"]
                );
                assert_eq!(bound(applications(&got, "", "N")), ["d(first: \"x\")"]);
                assert_eq!(bound(applications(&got, "", "Named")), ["d(second: 1, first: 2)"]);
            },
        );
    t.case(
            "引数の表: 残りの引数の位置と、それより後ろの、位置の引数は、まとめて一つの `ListValue`",
            || {
                let content = "decorator d(first: string, ...more: int) for model;\n@d(\"x\", 1, 2, 3, named: 0)\nmodel M { }\n@d(\"x\", 1)\nmodel One { }\n@d(\"x\")\nmodel None { }\ndecorator all(...more: int) for model;\n@all(1, 2)\nmodel All { }\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "", "M")),
                    ["d(first: \"x\", more: [1, 2, 3], named: 0)"]
                );
                assert_eq!(bound(applications(&got, "", "One")), ["d(first: \"x\", more: [1])"]);
                assert_eq!(bound(applications(&got, "", "All")), ["all(more: [1, 2])"]);
            },
        );
    t.case(
            "引数の表: 残りの引数にまとめる、位置の引数がなければ、`items` が空の `ListValue` を、末尾に",
            || {
                let content = "decorator d(first: string, ...more: int) for model;\n@d(\"x\")\nmodel None { }\n@d(first: \"x\")\nmodel Named { }\n@d\nmodel Bare { }\ndecorator plain(first: string) for model;\n@plain\nmodel Plain { }\n";
                let got = ir(content);
                assert_eq!(bound(applications(&got, "", "None")), ["d(first: \"x\", more: [])"]);
                assert_eq!(bound(applications(&got, "", "Named")), ["d(first: \"x\", more: [])"]);
                assert_eq!(bound(applications(&got, "", "Bare")), ["d(more: [])"]);
                assert_eq!(bound(applications(&ir("decorator d(...more: int) for model;\n@d(more: 1)\nmodel M { }\n"), "", "M")), ["d(more: 1, more: [])"]);
                assert_eq!(bound(applications(&got, "", "Plain")), ["plain()"]);
            },
        );
    t.case(
            "名前の表: 名前だけの union を指す名前は、その union を開いた `RefsValue`。宣言の引数の名前は、先",
            || {
                let content = "namespace a {\n  decorator d(...values: string) for model, op;\n  exception E1;\n  exception E2;\n  union Errors { E1; E2; Nope; }\n  union One { E1; }\n  union Empty { }\n  @d(Errors, One, Empty, [Errors])\n  model M { }\n  @d(Errors)\n  fn o(Errors: int): void;\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    [format!(
                        "a.d(values: [refs a.E1 | a.E2 | {MISSING_DECL}, refs a.E1, refs , [refs a.E1 | a.E2 | {MISSING_DECL}]])"
                    )]
                );
                assert_eq!(bound(applications(&got, "a", "a.o")), ["a.d(values: [ref $param:Errors])"]);
            },
        );
    t.case(
            "値の表: `[…]` は `ListValue`（中も、同じ表）、リテラル一つは `LiteralValue`、`duration` は、ナノ秒の `DurationLiteral`",
            || {
                let content = "decorator d(...values: string) for model;\nmodel T { }\n@d(\"s\", 3, 1.5, true, false, 5s, 2ms, [\"a\", [T, 1]], [])\nmodel M { }\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "", "M")),
                    ["d(values: [\"s\", 3, 1.5, true, false, 5000000000ns, 2000000ns, [\"a\", [ref T, 1]], []])"]
                );
            },
        );
}
