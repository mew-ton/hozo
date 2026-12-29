//! `Requirement.ANALYZER_REQ40` のケース。

use super::*;

pub(super) fn analyzer_req40(t: &mut Suite) {
    t.case(
            "state: `name`、`span`、`type`、`shape`、`element`。`project` は、持たない",
            || {
                let state = "@tag()\n  state orders: M[];";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {state}\n}}\n");
                let got = ir(&content);
                assert_eq!(
                    states(&got, "a"),
                    [&State { uses: Vec::new(),
                        name: "a.orders".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", &content, state)],
                        span: span_of(PATH, &content, state),
                        project: None,
                        type_: array_type(ref_type("a.M")),
                        shape: StateShape::List,
                        element: ref_type("a.M"),
                    }]
                );
            },
        );
    t.case(
        "デコレータのない state の `span` は、`state` から、終わりの `;` まで",
        || {
            let content = "model M { }\n/** 説明 */\nstate one: M;\n";
            let got = ir(content);
            assert_eq!(
                states(&got, "")[0].span,
                span_of(PATH, content, "state one: M;")
            );
        },
    );
    let m = || ref_type("M");
    let missing = || ref_type(MISSING_TYPE);
    let shapes: [(&str, Type, StateShape, Type); 19] = [
        ("single<M[]>", array_type(m()), StateShape::List, m()),
        ("single<M?>", optional_type(m()), StateShape::Nullable, m()),
        (
            "nullable<M?>",
            optional_type(m()),
            StateShape::Nullable,
            m(),
        ),
        (
            "M[] on K.A",
            case_type("K", &["A"], array_type(m())),
            StateShape::Single,
            case_type("K", &["A"], array_type(m())),
        ),
        ("E[]", array_type(missing()), StateShape::List, missing()),
        ("M[]", array_type(m()), StateShape::List, m()),
        ("list<M>", array_type(m()), StateShape::List, m()),
        (
            "M?[]",
            array_type(optional_type(m())),
            StateShape::List,
            m(),
        ),
        (
            "list<M?>",
            array_type(optional_type(m())),
            StateShape::List,
            m(),
        ),
        (
            "M[][]",
            array_type(array_type(m())),
            StateShape::List,
            array_type(m()),
        ),
        ("M?", optional_type(m()), StateShape::Nullable, m()),
        ("nullable<M>", optional_type(m()), StateShape::Nullable, m()),
        (
            "M[]?",
            optional_type(array_type(m())),
            StateShape::Nullable,
            array_type(m()),
        ),
        ("M", m(), StateShape::Single, m()),
        ("single<M>", m(), StateShape::Single, m()),
        (
            "string",
            core_type(CoreName::String),
            StateShape::Single,
            core_type(CoreName::String),
        ),
        ("Nope", missing(), StateShape::Single, missing()),
        ("Nope[]", array_type(missing()), StateShape::List, missing()),
        (
            "Nope?",
            optional_type(missing()),
            StateShape::Nullable,
            missing(),
        ),
    ];
    for (written, type_, shape, element) in shapes {
        t.case(&format!("形の表: state s: {written};"), || {
            let got = ir(&format!(
                "model M {{ }}\nexception E;\nclassify K of M {{ A; B; }}\nstate s: {written};\n"
            ));
            let found = states(&got, "");
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(
                (&found[0].type_, &found[0].shape, &found[0].element),
                (&type_, &shape, &element)
            );
        });
    }
    t.case("語彙のファイルの state も、IR に入る", || {
        let got = analyzed(
            &[(PATH, "model M { }\nstate own: M;\n")],
            &[(HTTP, "namespace http { state hits: string[]; }\n")],
        );
        assert_eq!(got.diagnostics, []);
        assert_eq!(decl_names(&got.program, ""), ["M", "own"]);
        assert_eq!(decl_names(&got.program, "http"), ["http.hits"]);
        assert_eq!(states(&got.program, "http")[0].span.file, HTTP);
    });
}
