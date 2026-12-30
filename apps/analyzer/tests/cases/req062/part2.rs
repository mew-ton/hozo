use super::*;

pub(super) fn cases(t: &mut Suite) {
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
            "値の表: `{…}` は `RecordValue`。項目は、書いた順に、名前と、この表で写した値",
            || {
                let content = "namespace a {\n  decorator d(v: unknown) for model;\n  ambient baseUrl: string;\n  model T { }\n  @d({ url: baseUrl, n: 1, inner: { t: T, items: [T | T, \"x\"] }, url: nope })\n  model M { }\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    [format!(
                        "a.d(v: {{url: ref a.baseUrl, n: 1, inner: {{t: ref a.T, items: [refs a.T | a.T, \"x\"]}}, url: ref {MISSING_DECL}}})"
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
