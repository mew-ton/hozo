//! `Requirement.ANALYZER_REQ62` から `Requirement.ANALYZER_REQ63` までのケース。

use super::*;

pub(super) fn analyzer_req62(t: &mut Suite) {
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
    t.case(
            "名前の表: 宣言を指す名前は `RefValue`、アームを持つ union の後ろの名前は `VariantValue`、classify の後ろの名前は `CaseValue`（アームとケースにあるかは、見ない）、ほかは、代わり `$missing:decl`",
            || {
                let content = "namespace b {\n  export model T { }\n}\nnamespace a {\n  decorator d(...values: string) for model;\n  model Ready { }\n  union Page { Ready: Ready; }\n  union Names { }\n  state phase: single<int>;\n  classify Actor of int { Customer; Staff; }\n  exception Gone;\n  classify Phase of phase { Early: 0; Late; }\n  classify Failure of any exception { Soft: any exception as Gone; }\n  @d(b.T, Page, Page.Ready, Page.Nope, Actor.Customer, Actor.Nope, Phase.Late, Failure.Soft, a.Page.Ready, Names.X, Ready.X, nope, nope.X, b.T.X)\n  model M { }\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    [format!(
                        "a.d(values: [ref b.T, ref a.Page, variant a.Page Ready, variant a.Page Nope, case a.Actor Customer, case a.Actor Nope, case a.Phase Late, case a.Failure Soft, variant a.Page Ready, ref {MISSING_DECL}, ref {MISSING_DECL}, ref {MISSING_DECL}, ref {MISSING_DECL}, ref {MISSING_DECL}])"
                    )]
                );
            },
        );
    t.case(
            "名前の表: op、exception、effect、read と、その引数に付けた適用の、修飾しない名前で、その宣言の引数の名前は、`$param:名前`。同じ名前の宣言より、先。ほかの要素では、引数の名前でない",
            || {
                let content = "namespace a {\n  decorator d(...values: string) for op, exception, effect, read, param, model;\n  state s: single<int>;\n  model id { }\n  @d(id, a.id, other)\n  fn o(@d(id, other) id: int, @d(id) other: int): void;\n  @d(id)\n  exception E(@d(id) id: string);\n  @d(id)\n  effect fn e(@d(id) id: int): effects s.put;\n  @d(id)\n  read fn r(@d(id) id: int): int reads s;\n  @d(id, other)\n  model M { }\n}\n";
                let got = ir(content);
                let own = |names: &str| vec![format!("a.d(values: [{names}])")];
                assert_eq!(
                    bound(applications(&got, "a", "a.o")),
                    own("ref $param:id, ref a.id, ref $param:other")
                );
                let params: Vec<Vec<String>> = param_applications(&got, "a", "a.o").into_iter().map(bound).collect();
                assert_eq!(
                    params,
                    [own("ref $param:id, ref $param:other"), own("ref $param:id")]
                );
                for name in ["a.E", "a.e", "a.r"] {
                    assert_eq!(bound(applications(&got, "a", name)), own("ref $param:id"), "{name}");
                    let params: Vec<Vec<String>> = param_applications(&got, "a", name).into_iter().map(bound).collect();
                    assert_eq!(params, [own("ref $param:id")], "{name}");
                }
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    own(&format!("ref a.id, ref {MISSING_DECL}"))
                );
            },
        );
    t.case(
            "値の表: `|` でつないだ名前は `RefsValue`。名前だけの union は、その `members` の `target`（代わり `$missing:member` は、`$missing:decl`）、ほかの宣言は、その `name`、ほか（リテラルも）は、代わり `$missing:decl`",
            || {
                let content = "namespace a {\n  decorator d(...values: string) for model;\n  exception E1;\n  exception E2;\n  union Errors { E1; E2; Nope; }\n  model T { }\n  union Page { Ready: T; }\n  @d(T | Page, Errors | T | nope | \"x\" | Page.Ready, [T | T])\n  model M { }\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    [format!(
                        "a.d(values: [refs a.T | a.Page, refs a.E1 | a.E2 | {MISSING_DECL} | a.T | {MISSING_DECL} | {MISSING_DECL} | {MISSING_DECL}, [refs a.T | a.T]])"
                    )]
                );
            },
        );
    t.case(
            "説明のコメントの、文章のあるデコレータのタグは、文章を、位置の引数に書いた適用で、要素の前の適用より先に、書いた順に並ぶ。`span` は、`@` から、名前まで。名前付きデコレータを指すタグの `args` は、その `alias.args`",
            || {
                let content = "namespace a {\n  decorator note(text: string) for op, field;\n  decorator other(words: string) for op, field;\n  decorator short = note(\"x\");\n  decorator fn tag(next: fn, label: string);\n  /**\n   * 説明。\n   * @a.note 一つ目の\n   *   続き\n   * @param p 引数\n   * @a.other 二つ目\n   * @b.nope 三つ目\n   * @a.short 四つ目\n   */\n  @tag(\"x\")\n  fn o(p: int): void;\n  model M {\n    /** @a.other フィールド */\n    f: string;\n  }\n}\n";
                let got = ir(content);
                let found = applications(&got, "a", "a.o");
                assert_eq!(
                    bound(found),
                    [
                        "a.note(text: \"一つ目の\\n  続き\")".to_string(),
                        "a.other(words: \"二つ目\")".to_string(),
                        format!("{MISSING_DECORATOR}()"),
                        "a.note via a.short(text: \"x\")".to_string(),
                        "a.tag(label: \"x\")".to_string(),
                    ]
                );
                let spans: Vec<&Span> = found.iter().map(|application| &application.span).collect();
                assert_eq!(
                    spans,
                    [
                        &span_of(PATH, content, "@a.note"),
                        &head_span(content, "@a.other 二つ目", 8),
                        &span_of(PATH, content, "@b.nope"),
                        &span_of(PATH, content, "@a.short"),
                        &span_of(PATH, content, "@tag(\"x\")"),
                    ]
                );
                let fields: Vec<Vec<String>> = models(&got, "a")[0]
                    .fields
                    .iter()
                    .map(|field| bound(&field.decorators))
                    .collect();
                assert_eq!(fields, [["a.other(words: \"フィールド\")"]]);
            },
        );
    t.case(
            "同じ種類を `targets` に持つ宣言が、いくつもあれば、先頭。名前が、頭に誤りのある宣言を指せば、指す宣言は、ない",
            || {
                let content = "namespace a {\n  decorator b(broken: string) for nope;\n  decorator b(first: string) for scalar;\n  @b(\"v\") scalar T extends string;\n  decorator k(first: string) for scalar;\n  decorator k(second: string) for scalar, model;\n  @k(\"v\") scalar S extends string;\n  @k(\"v\") model M { }\n}\n";
                let got = ir(content);
                assert_eq!(bound(applications(&got, "a", "a.S")), ["a.k(first: \"v\")"]);
                assert_eq!(bound(applications(&got, "a", "a.T")), [format!("{MISSING_DECORATOR}()")]);
                assert_eq!(bound(applications(&got, "a", "a.M")), ["a.k(second: \"v\")"]);
            },
        );
    t.case(
            "適用は、名前の指す先が、デコレータでなくても、同じ名前のデコレータの宣言に結ぶ。名前付きデコレータの元は、名前がデコレータを指すときだけで、ほかは、`decorator` が、代わりで、`args` は、空",
            || {
                let content = "namespace a {\n  model X { }\n  decorator X(label: string) for model;\n  decorator y = X(\"v\");\n  @X(\"v\")\n  @y\n  model M { }\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    ["a.X(label: \"v\")".to_string(), format!("{MISSING_DECORATOR} via a.y()")]
                );
                let alias = decorators(&got, "a")
                    .into_iter()
                    .find_map(|decorator| decorator.alias.clone());
                assert_eq!(
                    alias.map(|alias| (alias.target, alias.args)),
                    Some((MISSING_DECORATOR.to_string(), vec![]))
                );
            },
        );
    t.case(
        "語彙のファイルのデコレータにも結ぶ",
        || {
            let vocabulary =
                "namespace http {\n  export decorator route(path: string) for op, effect;\n}\n";
            let content = "namespace a {\n  @http.route(\"/x\")\n  fn o(): void;\n}\n";
            let got = analyzed(&[(PATH, content)], &[(HTTP, vocabulary)]).program;
            assert_eq!(
                bound(applications(&got, "a", "a.o")),
                ["http.route(path: \"/x\")"]
            );
        },
    );
}

pub(super) fn analyzer_req63(t: &mut Suite) {
    const STATES: &str = "state rows: list<int>;\n  state other: single<int>;\n  read fn all(): int[] reads rows;\n  effect fn add(): effects rows.post;\n  effect fn del(): effects rows.delete;\n";
    let op_carried = |content: &str, name: &str| -> Carried {
        let got = ir(content);
        let found = ops(&got, "a").into_iter().find(|op| op.name == name);
        found
            .unwrap_or_else(|| panic!("want the op {name}"))
            .carried
            .clone()
    };
    t.case(
            "op の `carried.reads` と `carried.effects` は、宣言の適用の順に、運ぶ宣言の `reads` と `effects` の要素。中身の同じ要素は、最初の一つだけ。`calls` は、空",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  decorator fn first(next: fn): reads other, all effects add, rows.put;\n  @repeatable\n  decorator fn second(next: fn): reads rows, other effects del, add, rows.put;\n  @second\n  @first\n  @second\n  fn o(): void reads rows effects add;\n}}\n"
                );
                assert_eq!(
                    op_carried(&content, "a.o"),
                    Carried {
                        reads: vec![
                            ReadRef::Direct(DirectRead { state: "a.rows".to_string() }),
                            ReadRef::Direct(DirectRead { state: "a.other".to_string() }),
                            named_read("a.all"),
                        ],
                        effects: vec![
                            named_effect("a.del"),
                            named_effect("a.add"),
                            direct_effect("a.rows", Operation::Put),
                        ],
                        calls: vec![],
                    }
                );
            },
        );
    t.case(
            "`state` が `$param:名前` の `DirectRead` は、その名前の引数の値の名前ごとに、`DirectRead`。state の `name` でない名前は、代わり `$missing:state`。その名前の引数がなければ、何も並べない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  @repeatable\n  decorator fn takes(next: fn, table: any state?, ...more: any state): reads table, other, more;\n  @takes(rows)\n  fn one(): void;\n  @takes()\n  fn empty(): void;\n  @takes(add, rows, other | rows, [rows, nope], \"x\")\n  fn many(): void;\n  @takes(table: rows)\n  @takes(table: other)\n  fn twice(): void;\n}}\n"
                );
                let states = |name: &str| -> Vec<String> {
                    let reads = op_carried(&content, name).reads.into_iter();
                    reads
                        .map(|read| match read {
                            ReadRef::Direct(read) => read.state,
                            ReadRef::Named(read) => format!("named {}", read.read),
                        })
                        .collect()
                };
                assert_eq!(states("a.one"), ["a.rows", "a.other"]);
                assert_eq!(states("a.empty"), ["a.other"]);
                assert_eq!(states("a.many"), [MISSING_STATE, "a.other", "a.rows"]);
                assert_eq!(states("a.twice"), ["a.rows", "a.other"]);
            },
        );
    t.case(
            "`effect` が `$param:名前` の `NamedEffect` は、その名前の引数の値の名前ごとに: effect は、その `name`、名前だけの union は、その `members` ごとに（effect でない `target` は、代わり）、ほかは、代わり `$missing:effect`",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  exception Gone;\n  union Both {{ del; Gone; add; }}\n  decorator fn takes(next: fn, ...write: any effect): effects write, rows.put;\n  @takes(add)\n  fn one(): void;\n  @takes()\n  fn empty(): void;\n  @takes(Both)\n  fn opened(): void;\n  @takes(del | add, [add, rows])\n  fn many(): void;\n  @takes(3)\n  fn literal(): void;\n  implicit effect fn log();\n  @takes(log)\n  fn quiet(): void;\n}}\n"
                );
                let put = direct_effect("a.rows", Operation::Put);
                assert_eq!(op_carried(&content, "a.one").effects, [named_effect("a.add"), put.clone()]);
                assert_eq!(op_carried(&content, "a.empty").effects, std::slice::from_ref(&put));
                assert_eq!(
                    op_carried(&content, "a.opened").effects,
                    [named_effect("a.del"), named_effect(MISSING_EFFECT), named_effect("a.add"), put.clone()]
                );
                assert_eq!(
                    op_carried(&content, "a.many").effects,
                    [named_effect("a.del"), named_effect("a.add"), named_effect(MISSING_EFFECT), put.clone()]
                );
                assert_eq!(op_carried(&content, "a.literal").effects, [named_effect(MISSING_EFFECT), put.clone()]);
                assert_eq!(op_carried(&content, "a.quiet").effects, [named_effect("a.log"), put]);
            },
        );
    t.case(
            "名前付きデコレータを指す適用は、`=` の後ろの名前が指す、先頭のデコレータの宣言が、その `alias.args` で運ぶ。`decorator` が代わりの適用と、運ぶ宣言が名前付きデコレータの適用は、何も運ばない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  decorator fn takes(next: fn, table: any state): reads table effects add;\n  decorator short = takes(other);\n  decorator twice = short();\n  @short\n  fn o(): void;\n  @twice\n  @nope\n  fn empty(): void;\n}}\n"
                );
                assert_eq!(
                    op_carried(&content, "a.o"),
                    Carried {
                        reads: vec![ReadRef::Direct(DirectRead { state: "a.other".to_string() })],
                        effects: vec![named_effect("a.add")],
                        calls: vec![],
                    }
                );
                assert_eq!(
                    op_carried(&content, "a.empty"),
                    Carried { reads: vec![], effects: vec![], calls: vec![] }
                );
            },
        );
    const HOOKS: &str = "implicit fn hook(): void;\n  implicit fn check(): void;\n  implicit read fn peek(): int;\n  read fn plain(): int reads rows;\n  implicit effect fn log();\n";
    let told = |calls: &[CarriedCall]| -> Vec<String> {
        calls
            .iter()
            .map(|call| {
                let callee = match &call.callee {
                    Callee::Op(callee) => callee.op.clone(),
                    Callee::Read(callee) => callee.read.clone(),
                    Callee::Effect(callee) => match &callee.effect {
                        EffectRef::Named(effect) => effect.effect.clone(),
                        EffectRef::Direct(effect) => effect.state.clone(),
                    },
                    Callee::Proceed(_) => "next".to_string(),
                };
                let from = match &call.from {
                    CarriedFrom::Decl(from) => format!("decl[{}]", from.index),
                    CarriedFrom::Param(from) => format!("{}[{}]", from.param, from.index),
                };
                let state = call.state.as_deref().unwrap_or("-");
                let writes = call
                    .writes
                    .as_ref()
                    .map_or("-".to_string(), |writes| writes.join("+"));
                let target = if call.target.is_some() { "target" } else { "-" };
                format!("{callee} {from} {state} {target} {writes}")
            })
            .collect()
    };
    t.case(
            "`carried.calls` は、宣言の適用、引数の適用（引数を書いた順）の順に、運ぶ宣言の `implicitCalls` の要素ごとに、一つ。中身の同じものも、寄せない。`from` の `index` は、その `decorators` の中の番号",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  @repeatable\n  decorator fn both(next: fn): implicit calls hook, check;\n  decorator plain for op, param;\n  @repeatable\n  decorator onParam for param: implicit calls check;\n  @plain\n  @both\n  @both\n  fn o(p: int, @onParam q: int, @plain @onParam @onParam r: int): void;\n}}\n"
                );
                assert_eq!(
                    told(&op_carried(&content, "a.o").calls),
                    [
                        "a.hook decl[1] - - -",
                        "a.check decl[1] - - -",
                        "a.hook decl[2] - - -",
                        "a.check decl[2] - - -",
                        "a.check q[0] - - -",
                        "a.check r[1] - - -",
                        "a.check r[2] - - -",
                    ]
                );
            },
        );
    t.case(
            "read の宣言の `carried.calls` の `state` は、`callee` が、`implicit` を書いた read のときだけ、その宣言の `state`。effect の宣言の `target` と `writes` は、`callee` が、`implicit` を書いた effect のときだけ、その宣言のもの。op の宣言は、どれも持たない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  decorator each for read, effect, op, param: implicit calls hook, peek, plain, log, add;\n  @each\n  read fn byId(@each id: int): int reads other;\n  @each\n  effect fn put(): effects other.put;\n  @each\n  implicit effect fn quiet();\n  @each\n  fn o(): void;\n}}\n"
                );
                let got = ir(&content);
                let read = reads(&got, "a").into_iter().find(|read| read.name == "a.byId").expect("read byId");
                assert_eq!(
                    told(&read.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] a.other - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - - -",
                        "a.add decl[0] - - -",
                        "a.hook id[0] - - -",
                        "a.peek id[0] a.other - -",
                        "a.plain id[0] - - -",
                        "a.log id[0] - - -",
                        "a.add id[0] - - -",
                    ]
                );
                let effect = |name: &str| {
                    let found = effects(&got, "a").into_iter().find(|effect| effect.name == name);
                    found.unwrap_or_else(|| panic!("want the effect {name}"))
                };
                let put = effect("a.put");
                assert_eq!(
                    told(&put.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] - - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - target a.other",
                        "a.add decl[0] - - -",
                    ]
                );
                assert_eq!(put.carried.calls[3].target, put.target);
                assert!(put.target.is_some());
                assert_eq!(
                    told(&effect("a.quiet").carried.calls)[3],
                    "a.log decl[0] - - -"
                );
                let op = ops(&got, "a").into_iter().find(|op| op.name == "a.o").expect("op o");
                assert_eq!(
                    told(&op.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] - - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - - -",
                        "a.add decl[0] - - -",
                    ]
                );
            },
        );
    t.case(
            "運ぶ宣言は、適用の指す宣言: 同じ名前の宣言は、付けた要素の種類を `targets` に持つ、先頭のもの。名前付きデコレータを指す適用では、元の、先頭のもの。同じ `name` の宣言が、いくつもあれば、名前の指す宣言は、先頭",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  decorator k for param: implicit calls hook;\n  decorator k for read: implicit calls peek;\n  decorator k for read, op: implicit calls check;\n  decorator k for effect: implicit calls log;\n  decorator viaK = k();\n  decorator fn takes(next: fn, table: any state, write: any effect): reads table effects write;\n  @k\n  read fn byId(@k id: int): int reads other;\n  @k\n  fn o(): void;\n  @k\n  effect fn e(): effects rows.put;\n  fn viaAlias(@viaK id: int): void;\n  model peek2 {{ }}\n  implicit read fn peek2(): int;\n  decorator late for read: implicit calls peek2;\n  @late\n  read fn byKey(): int reads other;\n  model twin {{ }}\n  state twin: single<int>;\n  effect fn twin(): effects rows.post;\n  @takes(twin, twin)\n  fn p(): void;\n}}\n"
                );
                let got = ir(&content);
                let read = reads(&got, "a").into_iter().find(|read| read.name == "a.byId").expect("read byId");
                assert_eq!(
                    told(&read.carried.calls),
                    ["a.peek decl[0] a.other - -", "a.hook id[0] - - -"]
                );
                assert_eq!(told(&op_carried(&content, "a.o").calls), ["a.check decl[0] - - -"]);
                let late = reads(&got, "a").into_iter().find(|read| read.name == "a.byKey").expect("read byKey");
                assert_eq!(late.carried.calls.len(), 1);
                assert_eq!(late.carried.calls[0].state, None);
                let effect = effects(&got, "a").into_iter().find(|effect| effect.name == "a.e").expect("effect e");
                assert_eq!(told(&effect.carried.calls), ["a.log decl[0] - target a.rows"]);
                assert_eq!(told(&op_carried(&content, "a.viaAlias").calls), ["a.hook id[0] - - -"]);
                assert_eq!(
                    op_carried(&content, "a.p"),
                    Carried {
                        reads: vec![ReadRef::Direct(DirectRead { state: MISSING_STATE.to_string() })],
                        effects: vec![named_effect(MISSING_EFFECT)],
                        calls: vec![],
                    }
                );
            },
        );
    t.case("語彙のファイルのデコレータの宣言も、運ぶ", || {
            let vocabulary = "namespace http {\n  implicit fn hook(): void;\n  export decorator route for op, effect: implicit calls hook;\n}\n";
            let content = "namespace a {\n  @http.route\n  fn o(): void;\n}\n";
            let got = analyzed(&[(PATH, content)], &[(HTTP, vocabulary)]).program;
            let op = ops(&got, "a").into_iter().find(|op| op.name == "a.o").expect("op o");
            assert_eq!(told(&op.carried.calls), ["http.hook decl[0] - - -"]);
        });
}
