//! `Requirement.ANALYZER_REQ106` のケース。

use super::*;

pub(super) fn analyzer_req106(t: &mut Suite) {
    const SPEC: &str = "namespace a {\n  exception E;\n  exception F;\n  decorator fn d():\n    throws E\n    outer throws F;\n  export model Tok { v: string; }\n  model In { token: Tok; name: string; }\n  /** 包み */\n  export model Wrap { in: In; opt: Tok?; n: int; }\n  state cur: single<Tok>;\n  state rows: list<string>;\n  effect fn add(): effects rows.post;\n  model Plain { n: int; }\n  bind cur to a.*;\n  @d\n  export fn guarded(t: Tok, n: string): void reads rows effects add;\n  export fn deep(w: Wrap, o: Wrap?): void;\n  fn hidden(t: Tok): void;\n  export fn mixed(p: Plain, w: Wrap): void;\n  export fn plain(n: string): void;\n  export fn plain(t: Tok): void;\n}\nnamespace b {\n  state cur: single<a.Tok>;\n  state alt: single<a.Tok>;\n  bind cur to a.*;\n  bind alt to a.*;\n}\n";
    let viewed = |viewer: &str| {
        let got = hozo_analyzer::ops().viewed(&ir(SPEC), &viewer.to_string());
        got.unwrap_or_else(|err| panic!("want no error, got {err}"))
    };
    let bound = |viewed: &Viewed, op: &str| -> Vec<String> {
        let each = viewed.ops.0[op].bound.iter();
        each.map(|position| format!("{} <- {}", position.path.join("."), position.state))
            .collect()
    };
    let params = |viewed: &Viewed, op: &str| -> Vec<String> {
        let each = viewed.ops.0[op].params.iter();
        each.map(|param| param.name.clone()).collect()
    };
    // model `a.Wrap` のフィールド `n` の型。
    let own_wrap_n = |program: &Program| -> Type {
        let spaces = program.namespaces.iter();
        let mut decls = spaces.flat_map(|space| space.decls.iter());
        let found = decls.find_map(|decl| match decl {
            Decl::Model(model) if model.name == "a.Wrap" => Some(model.fields[2].type_.clone()),
            _ => None,
        });
        found.expect("a.Wrap")
    };
    let reference = |target: &str| {
        Type::Ref(RefType {
            target: target.to_string(),
        })
    };
    t.case(
        "op の名前ごとに、一つ。同じ名前の宣言は、最初のもの",
        || {
            let got = viewed("c");
            let names: Vec<&str> = got.ops.0.keys().map(String::as_str).collect();
            assert_eq!(
                names,
                ["a.deep", "a.guarded", "a.hidden", "a.mixed", "a.plain"]
            );
            assert_eq!(params(&got, "a.plain"), ["n"]);
        },
    );
    t.case(
            "例外は、v から見て求めたもの: op の名前空間でなければ、outer throws の例外も。reads と pure は、signature のもの",
            || {
                let program = ir(SPEC);
                let own = ops(&program, "a").into_iter().find(|op| op.name == "a.guarded").unwrap();
                assert_eq!(own.signature.exceptions, ["a.E"]);
                let inside = &viewed("a").ops.0["a.guarded"];
                let outside = &viewed("b").ops.0["a.guarded"];
                assert_eq!(inside.exceptions, ["a.E"]);
                assert_eq!(outside.exceptions, ["a.E", "a.F"]);
                for seen in [inside, outside] {
                    assert_eq!(seen.reads, own.signature.reads);
                    assert_eq!(seen.reads, ["a.rows"]);
                    assert_eq!(seen.pure, own.signature.pure);
                    assert_eq!(seen.effects, own.signature.effects);
                    assert_eq!(seen.effects.len(), 1);
                }
            },
        );
    t.case(
            "bound は、namespace が v の bind が、op に当たる位置。同じ path は、最初の bind だけ。params は、その位置を除いたもの",
            || {
                let inside = viewed("a");
                assert_eq!(bound(&inside, "a.hidden"), ["t <- a.cur"]);
                assert_eq!(params(&inside, "a.hidden"), Vec::<String>::new());
                let outside = viewed("b");
                assert_eq!(bound(&outside, "a.guarded"), ["t <- b.cur"]);
                assert_eq!(params(&outside, "a.guarded"), ["n"]);
                assert_eq!(bound(&outside, "a.hidden"), Vec::<String>::new());
                assert_eq!(params(&outside, "a.hidden"), ["t"]);
                let apart = viewed("c");
                assert_eq!(bound(&apart, "a.guarded"), Vec::<String>::new());
                assert_eq!(params(&apart, "a.guarded"), ["t", "n"]);
                assert_eq!(apart.synthesized, vec![]);
            },
        );
    t.case(
            "フィールドが位置の model は、その位置を除いた model を合成する: 親が先。省略できる型は、省略できるまま",
            || {
                let program = ir(SPEC);
                let own = ops(&program, "a").into_iter().find(|op| op.name == "a.deep").unwrap();
                let got = viewed("b");
                assert_eq!(
                    bound(&got, "a.deep"),
                    ["w.in.token <- b.cur", "w.opt <- b.cur", "o.in.token <- b.cur", "o.opt <- b.cur"]
                );
                let seen = &got.ops.0["a.deep"].params;
                assert_eq!(seen[0].type_, reference("b.deep$w"));
                assert_eq!(
                    seen[1].type_,
                    Type::Optional(Box::new(OptionalType { of: reference("b.deep$o") }))
                );
                let models: Vec<&Model> = got
                    .synthesized
                    .iter()
                    .map(|decl| match decl {
                        Decl::Model(model) => model,
                        other => panic!("want a model, got {other:?}"),
                    })
                    .collect();
                let shape = |model: &Model| -> (String, Vec<String>) {
                    let fields = model.fields.iter().map(|field| field.name.clone());
                    (model.name.clone(), fields.collect())
                };
                let shapes: Vec<(String, Vec<String>)> = models.iter().map(|model| shape(model)).collect();
                let want = |name: &str, fields: &[&str]| -> (String, Vec<String>) {
                    (name.to_string(), fields.iter().map(|field| field.to_string()).collect())
                };
                assert_eq!(
                    shapes,
                    [
                        want("b.deep$w", &["in", "n"]),
                        want("b.deep$w$in", &["name"]),
                        want("b.deep$o", &["in", "n"]),
                        want("b.deep$o$in", &["name"]),
                        want("b.mixed$w", &["in", "n"]),
                        want("b.mixed$w$in", &["name"]),
                    ]
                );
                assert_eq!(got.ops.0["a.mixed"].params[0].type_, reference("a.Plain"));
                assert_eq!(models[0].fields[0].type_, reference("b.deep$w$in"));
                assert_eq!(models[0].fields[1].type_, own_wrap_n(&program));
                for (at, model) in models.iter().enumerate() {
                    let from = if at < 4 { "a.deep" } else { "a.mixed" };
                    assert_eq!(model.synthesized_from.as_deref(), Some(from));
                    assert!(!model.exported && model.description.is_none());
                }
                assert_eq!(models[0].span, own.params[0].span);
                assert_eq!(models[2].span, own.params[1].span);
                assert_ne!(models[1].span, models[0].span);
            },
        );
}
